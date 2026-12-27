// Changed for Gemma from gpui 0.3.0.
use crate::{
    AtlasTextureId, AtlasTextureKind, AtlasTile, Background, BorderStyle, Bounds, BoxShadow,
    ContentMask, Corners, CutPath, DevicePixels, DrawOrder, Edges, FontId, GlyphId, Hsla,
    MonochromeSprite, PaintQuad, PathPaint, Pixels, Point, PrimitiveKind, Quad, ScaledPixels,
    Shadow, SpriteAnimationId, TileId, TransformationMatrix, Window, point,
    scene::Placing, size,
};
use smallvec::SmallVec;
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::{Rc, Weak},
};

const FADES: u32 = 1 << 27;
const CLIPPED: u32 = 1 << 28;
const STEPPED: u32 = 1 << 29;

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
#[expect(missing_docs)]
pub struct Pose {
    pub whole: Point<f32>,
    pub part: Point<f32>,
    pub mask: Bounds<ScaledPixels>,
    pub clip: Bounds<ScaledPixels>,
    pub scale: f32,
    pub opacity: f32,
    pub fade: f32,
    pub letters: u32,
}

impl Pose {
    pub(crate) fn place(&mut self, placing: &Placing) {
        let corner = placing.place((self.whole + self.part).map(ScaledPixels));
        self.whole = corner.map(|v| v.0.floor());
        self.part = corner.map(|v| v.0) - self.whole;
        self.mask = placing.mask(self.mask);
        self.clip = placing.mask(self.clip);
        self.scale *= placing.scale;
        self.opacity *= placing.fade;
    }
}

#[derive(Clone, Copy, Default)]
#[expect(missing_docs)]
pub struct Within {
    pub clip: Option<Bounds<Pixels>>,
    pub fades: bool,
}

impl Within {
    fn bits(self) -> u32 {
        let clipped = if self.clip.is_some() { CLIPPED } else { 0 };
        clipped | if self.fades { FADES } else { 0 }
    }

    fn mask(self) -> ContentMask<ScaledPixels> {
        ContentMask {
            bounds: self.clip.unwrap_or_default().scale(1.),
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct LetterCut {
    pub bounds: Bounds<ScaledPixels>,
    pub tile: AtlasTile,
}

impl LetterCut {
    pub const BLANK: Self = Self {
        bounds: Bounds {
            origin: point(ScaledPixels(0.), ScaledPixels(0.)),
            size: size(ScaledPixels(0.), ScaledPixels(0.)),
        },
        tile: AtlasTile {
            texture_id: AtlasTextureId {
                index: 0,
                kind: AtlasTextureKind::Monochrome,
            },
            tile_id: TileId(0),
            padding: 0,
            bounds: Bounds {
                origin: point(DevicePixels(0), DevicePixels(0)),
                size: size(DevicePixels(0), DevicePixels(0)),
            },
        },
    };
}

#[expect(missing_docs)]
pub struct LetterCuts {
    pub(crate) scale: f32,
    pub(crate) generation: usize,
    pub list: RefCell<Vec<Option<Option<LetterCut>>>>,
}

#[expect(missing_docs)]
pub struct StencilPath {
    pub paint: PathPaint,
    pub cut: Option<CutPath>,
}

#[derive(Default)]
#[expect(missing_docs)]
pub struct Stencil {
    pub shadows: Vec<Shadow>,
    pub quads: Vec<Quad>,
    pub paths: RefCell<Vec<StencilPath>>,
    pub letters: Vec<MonochromeSprite>,
    pub names: [Vec<u32>; 4],
    pub layers: Vec<[u32; 4]>,
    pub glyphs: Vec<Rc<u32>>,
    pub place: Cell<(u64, [[u32; 4]; 2])>,
    pub recut: Cell<bool>,
    pub cuts: Cell<u64>,
    pub tiles: RefCell<Vec<Range<u32>>>,
    pub(crate) lettered: RefCell<Option<(Weak<LetterCuts>, Textures)>>,
}

#[expect(missing_docs)]
impl Stencil {
    pub const KINDS: [PrimitiveKind; 4] = [
        PrimitiveKind::Shadow,
        PrimitiveKind::Quad,
        PrimitiveKind::Path,
        PrimitiveKind::MonochromeSprite,
    ];

    pub fn record(name: u32) -> usize {
        name as usize & (1 << 24) - 1
    }

    pub fn end_layer(&mut self) {
        self.layers
            .push(self.names.each_ref().map(|names| names.len() as u32));
    }

    pub fn shadow(
        &mut self,
        within: Within,
        bounds: Bounds<Pixels>,
        corners: Corners<Pixels>,
        shadow: &BoxShadow,
    ) {
        self.names[0].push(self.shadows.len() as u32 | within.bits());
        let spread = size(shadow.spread_radius, shadow.spread_radius);
        self.shadows.push(Shadow {
            order: 0,
            blur_radius: shadow.blur_radius.scale(1.),
            bounds: bounds.scale(1.),
            corner_radii: Corners::default(),
            content_mask: within.mask(),
            color: shadow.color,
            shape_bounds: Bounds::new(shadow.offset, spread).scale(1.),
            shape_corner_radii: corners.scale(1.),
            inset: false.into(),
            pad: 0,
        });
    }

    pub fn quad(&mut self, within: Within, quad: &PaintQuad, step: Option<(Pixels, f32)>) {
        let bare = quad.border_widths == Edges::default();
        let border = !bare && !quad.border_color.is_transparent();
        if quad.background.is_transparent() && !border {
            return;
        }
        let name =
            self.quads.len() as u32 | within.bits() | if step.is_some() { STEPPED } else { 0 };
        let parts = if bare && quad.corner_radii == Corners::default() {
            1
        } else {
            5
        };
        self.names[1].extend((0..parts).map(|part| name | part << 24));
        let mut border_widths = quad.border_widths.scale(1.);
        if let Some((length, count)) = step {
            border_widths.left = length.scale(1.);
            border_widths.right = ScaledPixels(count);
        }
        self.quads.push(Quad {
            order: 0,
            border_style: quad.border_style,
            bounds: quad.bounds.scale(1.),
            content_mask: within.mask(),
            background: quad.background,
            border_color: quad.border_color,
            corner_radii: quad.corner_radii.scale(1.),
            border_widths,
        });
    }

    pub fn path(&mut self, within: Within, origin: Point<Pixels>, color: Background) -> usize {
        let paths = self.paths.get_mut();
        self.names[2].push(paths.len() as u32 | within.bits());
        paths.push(StencilPath {
            paint: PathPaint {
                bounds: Bounds::default(),
                content_mask: within.mask(),
                color,
                offset: origin.map(|v| v.0),
                even_odd: false.into(),
                growth: 1.,
            },
            cut: None,
        });
        paths.len() - 1
    }

    pub fn cut(&self, path: usize, cut: Option<CutPath>, scale: f32) {
        let path = &mut self.paths.borrow_mut()[path];
        if let Some(cut) = &cut {
            path.paint.bounds = cut.tiles.bounds();
            path.paint.even_odd = cut.even_odd.into();
            path.paint.growth = scale;
        }
        path.cut = cut;
        self.recut.set(true);
        self.cuts.set(0);
    }

    pub fn letter(
        &mut self,
        within: Within,
        at: Point<Pixels>,
        (font, glyph, font_size): (FontId, GlyphId, Pixels),
        color: Hsla,
        window: &mut Window,
    ) {
        let letter = window.stencil_letter(font, glyph, font_size, color);
        let slot = *letter;
        if !self.glyphs.contains(&letter) {
            self.glyphs.push(letter);
        }
        self.names[3].push(self.letters.len() as u32 | within.bits());
        self.letters.push(MonochromeSprite {
            order: 0,
            animation: SpriteAnimationId::NONE,
            tile: AtlasTile {
                tile_id: TileId(slot),
                ..LetterCut::BLANK.tile
            },
            bounds: Bounds::new(at, size(font_size, font_size)).scale(1.),
            content_mask: within.mask(),
            color,
            transformation: TransformationMatrix::unit(),
        });
    }
}

#[derive(Clone)]
#[expect(missing_docs)]
pub struct PlacedStencil {
    pub stencil: Rc<Stencil>,
    pub pose: Pose,
    pub letters: Option<PlacedLetters>,
    pub subpixel: bool,
    pub lowest: DrawOrder,
}

#[derive(Clone)]
#[expect(missing_docs)]
pub struct PlacedLetters {
    pub cuts: Rc<LetterCuts>,
    pub textures: Textures,
}

type Textures = SmallVec<[AtlasTextureId; 2]>;
