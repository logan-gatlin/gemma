use base64::{Engine as _, prelude::BASE64_STANDARD};
use e57::{
    CartesianCoordinate, E57Reader, E57Writer, Extension, Record, RecordDataType, RecordName,
    RecordValue,
};
use las::{
    Builder, Color, Point, Reader, Transform, Vector, Vlr, Writer,
    point::{Classification, Format},
};
use std::io::{self, BufReader, BufWriter, Cursor, Read, Seek, SeekFrom, Write};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn check_count(total: u64) -> Result<()> {
    if total > 50_000_000 {
        return Err(
            "This scan has more than 50 million points. Split it into smaller scans".into(),
        );
    }
    Ok(())
}

fn check_laz(file: &mut (impl Read + Seek)) -> Result<()> {
    let header = las::raw::Header::read_from(&mut *file)?;
    check_count(
        u64::from(header.number_of_point_records).max(
            header
                .large_file
                .unwrap_or_default()
                .number_of_point_records,
        ),
    )?;
    if header.offset_to_point_data > 16 << 20
        || header.point_data_record_length > 1024
        || header.number_of_variable_length_records > 16384
        || header.point_data_record_format & 128 == 0
    {
        return Err("This LAZ header is invalid or too large".into());
    }
    for _ in 0..header.number_of_variable_length_records {
        let mut record = [0; 54];
        file.read_exact(&mut record)?;
        let length = u16::from_le_bytes([record[20], record[21]]);
        let end = file.seek(SeekFrom::Current(length.into()))?;
        if end > header.offset_to_point_data.into() {
            return Err("This LAZ header runs into its points".into());
        }
    }
    if let Some(extra) = header.evlr {
        file.seek(SeekFrom::Start(extra.start_of_first_evlr))?;
        let mut record = [0; 28];
        file.read_exact(&mut record)?;
        if u64::from_le_bytes(record[20..].try_into()?) > 16 << 20 {
            return Err("This LAZ file has more than 16 MB of extra information".into());
        }
    }
    file.rewind()?;
    Ok(())
}

const LAS_NS: &str = "urn:gemma:las";
const COLOR: u8 = 1;
const INTENSITY: u8 = 2;
const CLASS: u8 = 4;
const RETURN: u8 = 8;
const RETURNS: u8 = 16;
const TIME: u8 = 32;
const STANDARD: u8 = 64;
const EXTENDED: u8 = 128;
const COLUMNS: [u8; 5] = [INTENSITY, CLASS, RETURN, RETURNS, TIME];

fn projection(crs: &mut Vec<u8>, id: u16, data: &[u8]) -> Result<()> {
    if crs.len() + data.len() + 6 > 1 << 20 {
        return Err("The scan coordinate system is too large".into());
    }
    crs.extend(id.to_le_bytes());
    crs.extend((data.len() as u32).to_le_bytes());
    crs.extend(data);
    Ok(())
}

fn records(mut text: &[u8]) -> Result<Vec<Vlr>> {
    let mut records = vec![];
    while !text.is_empty() {
        let mut head = [0; 6];
        text.read_exact(&mut head)?;
        let record_id = u16::from_le_bytes(head[..2].try_into()?);
        let size = u32::from_le_bytes(head[2..].try_into()?) as usize;
        if size > text.len()
            || !matches!(record_id, 2111 | 2112 | 34735..=34737)
            || records.len() >= 64
        {
            return Err("Invalid survey coordinate system".into());
        }
        let (data, rest) = text.split_at(size);
        records.push(Vlr {
            record_id,
            user_id: "LASF_Projection".into(),
            data: data.to_vec(),
            ..Default::default()
        });
        text = rest;
    }
    Ok(records)
}

fn coordinate_system(records: &[Vlr]) -> Result<Option<String>> {
    if let Some(v) = records.iter().find(|v| v.record_id == 2112) {
        return Ok(Some(
            std::str::from_utf8(&v.data)?
                .trim_end_matches(char::from(0))
                .to_string(),
        ));
    }
    if let Some(v) = records.iter().find(|v| v.record_id == 34735) {
        for key in [3072u16, 2048] {
            for entry in v.data.as_chunks::<8>().0.iter().skip(1) {
                if entry[..2] == key.to_le_bytes() && entry[2..6] == [0, 0, 1, 0] {
                    let code = u16::from_le_bytes(entry[6..].try_into()?);
                    if code != 32767 && code != 0 {
                        return Ok(Some(format!("EPSG:{code}")));
                    }
                }
            }
        }
    }
    if !records.is_empty() {
        return Err("Save this custom coordinate system as LAS or LAZ".into());
    }
    Ok(None)
}

fn e57_fields(cloud: &e57::PointCloud) -> [Option<usize>; 5] {
    COLUMNS.map(|flag| {
        cloud.prototype.iter().position(|p| match &p.name {
            RecordName::Intensity => flag == INTENSITY,
            RecordName::Unknown { name, .. } => {
                flag == CLASS && name.eq_ignore_ascii_case("classification")
            }
            RecordName::ReturnIndex => flag == RETURN,
            RecordName::ReturnCount => flag == RETURNS,
            RecordName::TimeStamp => flag == TIME,
            _ => false,
        })
    })
}

struct Sample<W> {
    output: W,
    count: u64,
    total: u64,
    index: u64,
    written: u64,
    flags: u8,
}

impl<W: Write> Sample<W> {
    fn new(mut output: W, total: u64, flags: u8, limit: u64, crs: &[u8]) -> Result<Self> {
        check_count(total)?;
        output.write_all(&total.to_le_bytes())?;
        output.write_all(&[flags])?;
        output.write_all(&(crs.len() as u32).to_le_bytes())?;
        output.write_all(crs)?;
        Ok(Self {
            output,
            total,
            count: total.min(limit),
            index: 0,
            written: 0,
            flags,
        })
    }

    fn push(&mut self, xyz: [f64; 3], rgb: [u16; 3], extra: [f64; 5]) -> Result<()> {
        if self.index >= self.total {
            return Err("This scan has more points than its header says".into());
        }
        if self.index == self.written * self.total / self.count {
            for value in xyz {
                self.output.write_all(&value.to_le_bytes())?;
            }
            if self.flags & COLOR != 0 {
                for channel in rgb {
                    self.output.write_all(&channel.to_le_bytes())?;
                }
            }
            for (flag, n) in COLUMNS.into_iter().zip(extra) {
                if self.flags & flag != 0 {
                    self.output.write_all(&n.to_le_bytes())?;
                }
            }
            self.written += 1;
        }
        self.index += 1;
        Ok(())
    }
}

fn open(path: &str, limit: u64, output: impl Write) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        let budget = libc::rlimit {
            rlim_cur: 1536 << 20,
            rlim_max: 1536 << 20,
        };
        if unsafe { libc::setrlimit(libc::RLIMIT_AS, &budget) } != 0 {
            return Err(io::Error::last_os_error().into());
        }
    }
    let mut file = BufReader::new(std::fs::File::open(path)?);
    let mut header = [0; 48];
    file.read_exact(&mut header)?;
    file.rewind()?;
    if &header[..8] == b"ASTM-E57" {
        if u64::from_le_bytes(header[40..48].try_into()?) > 65536
            || u64::from_le_bytes(header[32..40].try_into()?) > 16 << 20
        {
            return Err("The E57 header is too large".into());
        }
        let size = file.get_ref().metadata()?.len();
        let xml_offset = u64::from_le_bytes(header[24..32].try_into()?);
        let xml_size = u64::from_le_bytes(header[32..40].try_into()?);
        if size != u64::from_le_bytes(header[16..24].try_into()?)
            || xml_offset < 48
            || xml_offset >= size
            || xml_size > size - xml_offset
        {
            return Err("The E57 file ends before its metadata".into());
        }
        let mut reader = E57Reader::new(file)?;
        let clouds = reader.pointclouds();
        let total = clouds
            .iter()
            .try_fold(0u64, |sum, c| sum.checked_add(c.records))
            .ok_or("Too many E57 points")?;
        check_count(total)?;
        let mut crs = Vec::new();
        if let Some(text) = reader.coordinate_metadata().filter(|s| !s.is_empty()) {
            let mut data = text.as_bytes().to_vec();
            data.push(0);
            projection(&mut crs, 2112, &data)?;
        }
        let mut flags = u8::from(clouds.iter().any(|c| c.has_color()));
        if reader.extensions().iter().any(|ext| ext.url == LAS_NS) {
            let xml = resvg::usvg::roxmltree::Document::parse(reader.xml())?;
            for node in xml.root_element().children() {
                if node.has_tag_name((LAS_NS, "projectionRecords")) {
                    let data = BASE64_STANDARD.decode(node.text().unwrap_or_default())?;
                    if data.len() > 1 << 20
                        || coordinate_system(&records(&data)?)?.as_deref()
                            != reader.coordinate_metadata()
                    {
                        return Err("The E57 coordinate systems disagree".into());
                    }
                    crs = data;
                }
                if node.has_tag_name((LAS_NS, "standardGpsTime")) && node.text() == Some("1") {
                    flags |= STANDARD;
                }
            }
        }
        for cloud in &clouds {
            if cloud.prototype.len() > 256 {
                return Err("Too many E57 point fields".into());
            }
            for (flag, index) in COLUMNS.into_iter().zip(e57_fields(cloud)) {
                if index.is_some() {
                    flags |= flag;
                }
            }
        }
        let mut sample = Sample::new(output, total, flags, limit, &crs)?;
        let mut raw = if flags & !COLOR != 0 {
            Some(E57Reader::new(BufReader::new(std::fs::File::open(path)?))?)
        } else {
            None
        };
        for cloud in clouds {
            if cloud.records == 0 {
                continue;
            }
            let indices = e57_fields(&cloud);
            let mut records = raw.as_mut().map(|r| r.pointcloud_raw(&cloud)).transpose()?;
            let mut points = reader.pointcloud_simple(&cloud)?;
            points.intensity_to_color(false);
            for point in points {
                let point = point?;
                let xyz = match point.cartesian {
                    CartesianCoordinate::Valid { x, y, z } => [x, y, z],
                    _ => [f64::NAN; 3],
                };
                let rgb = point.color.map_or([65535; 3], |c| {
                    [c.red, c.green, c.blue].map(|v| (v * 65535.).round() as u16)
                });
                let mut extra = [0.; 5];
                if let Some(records) = &mut records {
                    let row = records.next().ok_or("Missing E57 attributes")??;
                    for (k, index) in indices.iter().enumerate() {
                        if let Some(i) = *index {
                            extra[k] = row[i].to_f64(&cloud.prototype[i].data_type)?;
                            if COLUMNS[k] == RETURN {
                                extra[k] += 1.;
                            }
                        }
                    }
                }
                sample.push(xyz, rgb, extra)?;
            }
        }
    } else {
        check_laz(&mut file)?;
        let mut reader = Reader::new(file)?;
        let mut left = reader.header().number_of_points();
        let head = reader.header();
        let format = head.point_format();
        let mut crs = Vec::new();
        for v in head
            .all_vlrs()
            .filter(|v| v.is_crs() || v.user_id == "LASF_Projection" && v.record_id == 2111)
        {
            projection(&mut crs, v.record_id, &v.data)?;
        }
        let flags = INTENSITY
            | CLASS
            | RETURN
            | RETURNS
            | u8::from(format.has_color)
            | if format.has_gps_time { TIME } else { 0 }
            | if head.gps_time_type().is_standard() {
                STANDARD
            } else {
                0
            };
        let extended = format.is_extended;
        let mut sample = Sample::new(output, left, flags, limit, &crs)?;
        while left != 0 {
            let block = reader.read_points(left.min(8192))?;
            if block.is_empty() {
                return Err("This LAZ file ends too soon".into());
            }
            for point in block.points() {
                let point = point?;
                let rgb = point.color.map_or([0; 3], |c| [c.red, c.green, c.blue]);
                let class = if !extended && point.is_overlap {
                    12
                } else {
                    u8::from(point.classification)
                };
                sample.push(
                    [point.x, point.y, point.z],
                    rgb,
                    [
                        point.intensity.into(),
                        class.into(),
                        point.return_number.into(),
                        point.number_of_returns.into(),
                        point.gps_time.unwrap_or_default(),
                    ],
                )?;
            }
            left -= block.len() as u64;
        }
    }
    Ok(())
}

fn number(input: &mut dyn Read) -> io::Result<f64> {
    let mut bytes = [0; 8];
    input.read_exact(&mut bytes)?;
    Ok(f64::from_le_bytes(bytes))
}

fn save(kind: &str, mut input: impl Read, mut output: impl Write) -> Result<()> {
    let mut header = [0; 9];
    input.read_exact(&mut header)?;
    let count = u32::from_le_bytes(header[..4].try_into()?);
    let flags = header[4];
    let color = flags & COLOR != 0;
    let length = u32::from_le_bytes(header[5..9].try_into()?) as usize;
    if length > 1 << 20 {
        return Err("The coordinate system is too large".into());
    }
    let mut crs = vec![0; length];
    input.read_exact(&mut crs)?;
    let records = records(&crs)?;
    let attributes = |input: &mut dyn Read| -> Result<[f64; 5]> {
        let mut row = [0., 0., 1., 1., 0.];
        for (flag, n) in COLUMNS.into_iter().zip(&mut row) {
            if flags & flag != 0 {
                *n = number(input)?;
            }
        }
        Ok(row)
    };
    if count > 8_000_000 {
        return Err("This scan is too large to save".into());
    }
    let mut bytes = Cursor::new(Vec::new());
    if kind == "e57" {
        let guid = || uuid::Uuid::new_v4().braced().to_string();
        let mut file = E57Writer::new(&mut bytes, &guid())?;
        let mut fields = vec![
            Record::CARTESIAN_X_F64,
            Record::CARTESIAN_Y_F64,
            Record::CARTESIAN_Z_F64,
        ];
        if color {
            fields.extend([
                Record::COLOR_RED_U8,
                Record::COLOR_GREEN_U8,
                Record::COLOR_BLUE_U8,
            ]);
        }
        let metadata = coordinate_system(&records)?;
        if metadata
            .as_ref()
            .is_some_and(|s| s.contains("]]>") || s.contains(char::from(0)))
        {
            return Err("The scan coordinate system is invalid".into());
        }
        file.set_coordinate_metadata(metadata);
        let mut extensions = String::new();
        if records.iter().any(|v| v.record_id != 2112) {
            extensions.push_str(&format!(
                "<las:projectionRecords type=\"String\">{}</las:projectionRecords>\n",
                BASE64_STANDARD.encode(&crs)
            ));
        }
        if flags & STANDARD != 0 {
            extensions.push_str("<las:standardGpsTime type=\"Integer\">1</las:standardGpsTime>\n");
        }
        if flags & CLASS != 0 || !extensions.is_empty() {
            file.register_extension(Extension::new("las", LAS_NS))?;
        }
        let integer = RecordDataType::Integer { min: 0, max: 255 };
        let double = RecordDataType::Double {
            min: None,
            max: None,
        };
        if flags & INTENSITY != 0 {
            fields.push(Record {
                name: RecordName::Intensity,
                data_type: double.clone(),
            });
        }
        if flags & CLASS != 0 {
            fields.push(Record {
                name: RecordName::Unknown {
                    namespace: "las".into(),
                    name: "classification".into(),
                },
                data_type: integer.clone(),
            });
        }
        if flags & (RETURN | RETURNS) != 0 {
            for name in [RecordName::ReturnIndex, RecordName::ReturnCount] {
                fields.push(Record {
                    name,
                    data_type: integer.clone(),
                });
            }
        }
        if flags & TIME != 0 {
            fields.push(Record {
                name: RecordName::TimeStamp,
                data_type: double,
            });
        }
        let mut points = file.add_pointcloud(&guid(), fields)?;
        for _ in 0..count {
            let mut row = Vec::with_capacity(6);
            for _ in 0..3 {
                row.push(RecordValue::Double(number(&mut input)?));
            }
            if color {
                let mut rgb = [0; 3];
                input.read_exact(&mut rgb)?;
                row.extend(rgb.map(|v| RecordValue::Integer(v.into())));
            }
            let [intensity, class, r, n, time] = attributes(&mut input)?;
            if flags & INTENSITY != 0 {
                row.push(RecordValue::Double(intensity));
            }
            if flags & CLASS != 0 {
                row.push(RecordValue::Integer(class as i64));
            }
            if flags & (RETURN | RETURNS) != 0 {
                row.push(RecordValue::Integer((r as i64 - 1).max(0)));
                row.push(RecordValue::Integer((n as i64).max(1)));
            }
            if flags & TIME != 0 {
                row.push(RecordValue::Double(time));
            }
            points.add_point(row)?;
        }
        points.finalize()?;
        file.finalize_customized_xml(|mut xml| {
            if let Some(end) = xml.rfind("</e57Root>") {
                xml.insert_str(end, &extensions);
            }
            Ok(xml)
        })?;
    } else {
        let extended = flags & EXTENDED != 0;
        let wkt = records.iter().any(|v| v.record_id == 2112);
        if wkt && coordinate_system(&records)?.is_some_and(|text| text.starts_with("EPSG:")) {
            return Err("LAS needs a full coordinate system definition for this EPSG code".into());
        }
        let modern = extended || wkt || records.iter().any(|v| v.data.len() > 65535);
        let mut builder = Builder::from((1, if modern { 4 } else { 2 }));
        builder.has_wkt_crs = wkt;
        (builder.vlrs, builder.evlrs) = records.into_iter().partition(|v| v.data.len() <= 65535);
        builder.gps_time_type = if flags & STANDARD != 0 {
            las::GpsTimeType::Standard
        } else {
            las::GpsTimeType::Week
        };
        builder.point_format = Format::new(if extended {
            6 + u8::from(color)
        } else {
            2 * u8::from(color) + u8::from(flags & TIME != 0)
        })?;
        builder.point_format.is_compressed = kind == "laz";
        builder.generating_software = "Gemma".into();
        let mut axis = || -> io::Result<Transform> {
            Ok(Transform {
                scale: number(&mut input)?,
                offset: number(&mut input)?,
            })
        };
        builder.transforms = Vector {
            x: axis()?,
            y: axis()?,
            z: axis()?,
        };
        let mut file = Writer::new(bytes, builder.into_header()?)?;
        for _ in 0..count {
            let [x, y, z] = [
                number(&mut input)?,
                number(&mut input)?,
                number(&mut input)?,
            ];
            let color = if color {
                let mut rgb = [0; 6];
                input.read_exact(&mut rgb)?;
                let [r, g, b] = [0, 2, 4].map(|k| u16::from_le_bytes([rgb[k], rgb[k + 1]]));
                Some(Color::new(r, g, b))
            } else {
                None
            };
            let [intensity, class, r, n, time] = attributes(&mut input)?;
            let overlap = class == 12.;
            file.write_point(Point {
                x,
                y,
                z,
                color,
                intensity: intensity as u16,
                classification: Classification::new(if overlap { 1 } else { class as u8 })?,
                is_overlap: overlap,
                return_number: r as u8,
                number_of_returns: n as u8,
                gps_time: (extended || flags & TIME != 0).then_some(time),
                ..Default::default()
            })?;
        }
        bytes = file.into_inner()?;
    }
    output.write_all(bytes.get_ref())?;
    Ok(())
}

pub fn command(mut words: impl Iterator<Item = String>) -> i32 {
    let kind = words.next().unwrap_or_default();
    let mut out = BufWriter::new(io::stdout().lock());
    let result = match kind.as_str() {
        "open" => open(
            &words.next().unwrap_or_default(),
            words
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0)
                .clamp(1, 4_000_000),
            &mut out,
        ),
        "las" | "laz" | "e57" => save(&kind, BufReader::new(io::stdin().lock()), &mut out),
        _ => return 1,
    };
    if let Err(error) = result.and_then(|()| Ok(out.flush()?)) {
        eprintln!("{error}");
        return 1;
    }
    0
}
