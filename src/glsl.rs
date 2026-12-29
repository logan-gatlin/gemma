use indexmap::{IndexMap, IndexSet};
use naga::{
    AddressSpace, ArraySize, BinaryOperator, Binding, Block, BuiltIn, EntryPoint, Expression,
    Function, GlobalVariable, Handle, ImageClass, Literal, Module, Scalar, ScalarKind, ShaderStage,
    Statement, StorageAccess, SwizzleComponent, Type, TypeInner, UnaryOperator,
    back::{glsl, pipeline_constants::process_overrides},
    compact::{KeepUnused, compact},
    front::wgsl,
    proc::BoundsCheckPolicies,
    valid::{Capabilities, ValidationFlags, Validator},
};
use regex::{Captures, Regex, Replacer};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    mem,
};

const SPARE: u32 = 100;
const MOST: usize = 16;
const SWITCHES: usize = 6;
const WRITES: &str = "writes a list";
const DEEP: u8 = 12;
const MAIN: &str = "void main() {";
const BITS: &str = "int gemma_bits(uint v) { v -= (v >> 1u) & 0x55555555u; v = (v & 0x33333333u) + ((v >> 2u) & 0x33333333u); return int((((v + (v >> 4u)) & 0x0F0F0F0Fu) * 0x01010101u) >> 24u); }\n";
const POINTS: &str = "uniform ivec2 gemma_room;
uniform int gemma_skip;
uniform uint gemma_each;
flat out uint gemma_put;
uint gemma_puts = 0u, gemma_place = 0xffffffffu, gemma_wanted;
#define gl_GlobalInvocationID uvec3(uint(gl_VertexID) / gemma_each, 0u, 0u)
";
const POINT: &str = "  uvec2 room = uvec2(gemma_room);
  vec2 at = (vec2(ivec2(gemma_place % room.x, gemma_place / room.x) - ivec2(0, gemma_skip)) + 0.5) / vec2(room);
  gl_Position = gemma_place == 0xffffffffu ? vec4(2, 2, 2, 1) : vec4(2.0 * at - 1.0, 0, 1);
  gl_PointSize = 1.0;
";

type Fault = String;

#[derive(Deserialize)]
pub struct Noted {
    codes: Vec<String>,
    pipes: Vec<(u8, Pipe)>,
}

#[derive(Deserialize)]
struct Pipe {
    vertex: Option<Step>,
    fragment: Option<Step>,
    compute: Option<Step>,
}

#[derive(Deserialize)]
struct Step {
    module: usize,
    #[serde(rename = "entryPoint")]
    entry: String,
    #[serde(default)]
    constants: Map<String, Value>,
}

#[derive(Clone, Serialize)]
struct Place {
    name: String,
    group: u32,
    binding: u32,
}

#[derive(Serialize)]
struct List {
    #[serde(flatten)]
    place: Place,
    start: u32,
    stride: u32,
}

#[derive(Serialize)]
struct Texture {
    #[serde(flatten)]
    place: Place,
    sampler: Option<(u32, u32)>,
    plain: bool,
    arrayed: bool,
    depth: bool,
}

#[derive(Serialize)]
struct Written {
    #[serde(flatten)]
    place: Place,
    each: u32,
}

#[derive(Default, Serialize)]
struct Turned {
    text: String,
    blocks: Vec<Place>,
    lists: Vec<List>,
    textures: Vec<Texture>,
    writes: Vec<Written>,
    images: Vec<Place>,
    masked: bool,
    room: [u32; 2],
}

fn pattern(text: &str) -> Regex {
    Regex::new(text).unwrap()
}

fn swapped(text: &str, from: &str, to: impl Replacer) -> String {
    pattern(from).replace_all(text, to).into_owned()
}

fn close(text: &str, open: usize) -> usize {
    let mut deep = 0;
    for (at, sign) in text.bytes().enumerate().skip(open) {
        deep += i32::from(matches!(sign, b'(' | b'['));
        deep -= i32::from(matches!(sign, b')' | b']'));
        if deep == 0 {
            return at;
        }
    }
    text.len() - 1
}

fn parts(text: &str) -> Vec<&str> {
    let (mut parts, mut from, mut at) = (vec![], 0, 0);
    while at < text.len() {
        match text.as_bytes()[at] {
            b'(' | b'[' => at = close(text, at),
            b',' => {
                parts.push(&text[from..at]);
                from = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    parts.push(&text[from..]);
    parts
}

fn calls(text: &str, head: &str, with: &mut dyn FnMut(&str) -> String) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find(head) {
        let inside = at + head.len();
        let longer = |sign: char| sign.is_alphanumeric() || sign == '_';
        if rest[..at].ends_with(longer) {
            out += &rest[..inside];
            rest = &rest[inside..];
            continue;
        }
        let end = close(rest, inside - 1);
        out += &rest[..at];
        let inner = calls(&rest[inside..end], head, with);
        out += &with(&inner);
        rest = &rest[end + 1..];
    }
    out + rest
}

fn padded(found: &Captures) -> String {
    let (name, kind) = (&found[1], &found[2]);
    let gaps = match kind {
        "vec4f" => 0,
        "vec3f" => 1,
        "vec2f" => 2,
        _ => 3,
    };
    let gaps = (0..gaps).map(|k| format!(", {name}_gap{k}: f32"));
    format!("{name}: {kind}{}", gaps.collect::<String>())
}

struct Template {
    from: usize,
    to: usize,
    name: String,
    param: String,
    at: usize,
}

fn templates(code: &str) -> Vec<Template> {
    let picture = pattern(r"^\s*(\w+)\s*:\s*texture_");
    let heads = pattern(r"\bfn (\w+)\(");
    let found = heads.captures_iter(code).filter_map(|found| {
        let head = found.get(0)?;
        let end = close(code, head.end() - 1);
        let params = swapped(&code[head.end()..end], "<[^<>]*>", |own: &Captures| {
            own[0].replace(',', ";")
        });
        let (at, param) = parts(&params).iter().enumerate().find_map(|(at, one)| {
            let own = picture.captures(one)?;
            Some((at, own[1].to_owned()))
        })?;
        let mut deep = 0;
        let last = code[end..].char_indices().find(|(_, sign)| {
            deep += i32::from(*sign == '{') - i32::from(*sign == '}');
            *sign == '}' && deep == 0
        })?;
        Some(Template {
            from: head.start(),
            to: end + last.0 + 1,
            name: found[1].to_owned(),
            param,
            at,
        })
    });
    found.collect()
}

fn without(list: &str, at: usize) -> (String, String) {
    let list = swapped(list, "<[^<>]*>", |own: &Captures| own[0].replace(',', ";"));
    let mut words = parts(&list);
    let own = words.remove(at).trim().to_owned();
    (own, words.join(",").replace(';', ","))
}

fn apart(code: &str) -> String {
    let mut code = code.to_owned();
    loop {
        let known = templates(&code);
        let calls_of = |one: &Template| format!("{}(", one.name);
        let Some(next) = known.iter().find(|one| {
            let mut others = known.iter().filter(|other| other.name != one.name);
            !others.any(|other| code[other.from..other.to].contains(&calls_of(one)))
        }) else {
            return code;
        };
        let head = calls_of(next);
        let whole = code[next.from..next.to].to_owned();
        code.replace_range(next.from..next.to, "");
        let mut given = BTreeSet::new();
        code = calls(&code, &head, &mut |inside| {
            let mut words = parts(inside);
            let own = words.remove(next.at).trim();
            given.insert(own.to_owned());
            format!("{}_{own}({})", next.name, words.join(","))
        });
        let open = "fn ".len() + head.len();
        let end = close(&whole, open - 1);
        let (_, params) = without(&whole[open..end], next.at);
        for own in given {
            let param = format!(r"\b{}\b", next.param);
            let body = swapped(&whole[end..], &param, own.as_str());
            code += &format!("\nfn {}_{own}({params}{body}", next.name);
        }
    }
}

fn eased(code: &str) -> String {
    let code = swapped(code, r"//[^\n]*|(?s:/\*.*?\*/)", "");
    let mut code = swapped(&apart(&code), r"@size\(16\) (\w+): (\w+)", padded);
    let texture = r"@group\((\d+)\) @binding\((\d+)\) var (\w+): (texture_\w+)(?:<f32>)?;";
    let found: Vec<_> = pattern(texture)
        .captures_iter(&code)
        .map(|found| found.extract::<4>().1.map(str::to_owned))
        .collect();
    for [group, binding, name, kind] in found {
        let first: u32 = binding.parse().unwrap();
        let (deep, many) = (kind.contains("_depth"), kind.contains("_multisampled"));
        let told = |name: &str, kind: &str, more: u32| {
            let binding = first + more * SPARE;
            format!("@group({group}) @binding({binding}) var {name}: {kind};\n")
        };
        let whole = if deep && !many {
            &kind
        } else {
            "texture_2d<f32>"
        };
        if many {
            let old = format!(r"@group\({group}\) @binding\({binding}\) var {name}: [^;]+;\n?");
            code = swapped(&code, &old, told(&name, whole, 0));
        }
        let mut samplers: Vec<String> = vec![];
        let sampled = format!(r"(textureSample\w*\(\s*){name}(\s*,\s*)(\w+)");
        code = swapped(&code, &sampled, |found: &Captures| {
            let known = samplers.iter().position(|own| *own == found[3]);
            let at = known.unwrap_or_else(|| {
                samplers.push(found[3].to_owned());
                samplers.len() - 1
            });
            let more = if at == 0 {
                String::new()
            } else {
                format!("_{at}")
            };
            format!("{}{name}{more}{}{}", &found[1], &found[2], &found[3])
        });
        for at in 1..samplers.len() as u32 {
            code += &told(&format!("{name}_{at}"), whole, at + 1);
        }
        if !deep && !many {
            continue;
        }
        let plain = if many {
            name.clone()
        } else {
            format!("{name}_plain")
        };
        code = calls(&code, "textureLoad(", &mut |inside| {
            let mut words = parts(inside);
            if words[0].trim() != name {
                return format!("textureLoad({inside})");
            }
            words[0] = &plain;
            if many {
                *words.last_mut().unwrap() = " 0";
            }
            let part = if deep { ".r" } else { "" };
            format!("textureLoad({}){part}", words.join(","))
        });
        if many {
            continue;
        }
        if samplers.is_empty() {
            let sized = format!(r"(textureDimensions\(\s*){name}\b");
            code = swapped(&code, &sized, format!("${{1}}{plain}"));
        }
        let kind = kind.replace("_depth", "") + "<f32>";
        code += &told(&plain, &kind, 1);
    }
    code
}

fn read(scalar: Scalar, word: &str) -> String {
    match scalar.kind {
        ScalarKind::Float => format!("uintBitsToFloat({word})"),
        ScalarKind::Sint => format!("int({word})"),
        _ => word.into(),
    }
}

fn named(module: &Module, ty: Handle<Type>) -> String {
    let words = |scalar: Scalar| match scalar.kind {
        ScalarKind::Float => ("float", "vec"),
        ScalarKind::Sint => ("int", "ivec"),
        ScalarKind::Uint => ("uint", "uvec"),
        _ => ("bool", "bvec"),
    };
    match &module.types[ty].inner {
        TypeInner::Scalar(scalar) => words(*scalar).0.into(),
        TypeInner::Vector { size, scalar } => format!("{}{}", words(*scalar).1, *size as u8),
        TypeInner::Matrix { columns, rows, .. } => format!("mat{}x{}", *columns as u8, *rows as u8),
        _ => module.types[ty].name.clone().unwrap_or_default(),
    }
}

fn loaded(module: &Module, ty: Handle<Type>, own: &str, at: u32) -> Result<String, Fault> {
    let row = |at: u32| format!("{own}_row(at + {}u)", at / 16);
    let vector = |at: u32, size: usize, scalar: Scalar| {
        let first = (at / 4 % 4) as usize;
        let signs = "xyzw".get(first..first + size);
        let signs = signs.ok_or("a vector over two rows")?;
        Ok::<_, Fault>(read(scalar, &format!("{}.{signs}", row(at))))
    };
    let parts: Result<Vec<_>, Fault> = match &module.types[ty].inner {
        TypeInner::Scalar(scalar) => return vector(at, 1, *scalar),
        TypeInner::Vector { size, scalar } => return vector(at, *size as usize, *scalar),
        TypeInner::Matrix {
            columns,
            rows,
            scalar,
        } => {
            let stride = if *rows as u8 == 2 { 8 } else { 16 };
            let columns = 0..*columns as u32;
            columns
                .map(|column| vector(at + column * stride, *rows as usize, *scalar))
                .collect()
        }
        TypeInner::Struct { members, .. } => members
            .iter()
            .map(|member| loaded(module, member.ty, own, at + member.offset))
            .collect(),
        other => return Err(format!("a list of {other:?}")),
    };
    Ok(format!("{}({})", named(module, ty), parts?.join(", ")))
}

fn standard(module: &Module, ty: Handle<Type>) -> (u32, u32) {
    match &module.types[ty].inner {
        TypeInner::Scalar(_) => (4, 4),
        TypeInner::Vector { size, .. } => match *size as u32 {
            2 => (8, 8),
            size => (16, 4 * size),
        },
        TypeInner::Matrix { columns, .. } => (16, 16 * *columns as u32),
        TypeInner::Array {
            base,
            size: ArraySize::Constant(many),
            ..
        } => (
            16,
            standard(module, *base).1.next_multiple_of(16) * many.get(),
        ),
        TypeInner::Struct { members, .. } => {
            let end = members.iter().fold(0u32, |at, member| {
                let (align, size) = standard(module, member.ty);
                at.next_multiple_of(align) + size
            });
            (16, end.next_multiple_of(16))
        }
        _ => (16, 16),
    }
}

fn is_standard(module: &Module, ty: Handle<Type>) -> bool {
    match &module.types[ty].inner {
        TypeInner::Struct { members, .. } => {
            let mut end = 0u32;
            members.iter().all(|member| {
                let (align, size) = standard(module, member.ty);
                let at = end.next_multiple_of(align);
                end = at + size;
                at == member.offset && is_standard(module, member.ty)
            })
        }
        TypeInner::Array { base, stride, .. } => {
            standard(module, *base).1.next_multiple_of(16) == *stride && is_standard(module, *base)
        }
        _ => true,
    }
}

struct Settled<'a> {
    module: &'a Module,
    known: BTreeMap<Handle<Function>, bool>,
}

impl Settled<'_> {
    fn is(&self, function: &Function, at: Handle<Expression>, deep: u8) -> Option<bool> {
        let deep = deep.checked_sub(1)?;
        let is = |at| self.is(function, at, deep);
        match function.expressions[at] {
            Expression::Literal(Literal::Bool(own)) => Some(own),
            Expression::Constant(own) => {
                let init = self.module.constants[own].init;
                match self.module.global_expressions[init] {
                    Expression::Literal(Literal::Bool(own)) => Some(own),
                    _ => None,
                }
            }
            Expression::Unary {
                op: UnaryOperator::LogicalNot,
                expr,
            } => is(expr).map(|own| !own),
            Expression::Binary { op, left, right } => {
                let end = match op {
                    BinaryOperator::LogicalAnd => false,
                    BinaryOperator::LogicalOr => true,
                    _ => return None,
                };
                match (is(left), is(right)) {
                    (Some(own), _) | (_, Some(own)) if own == end => Some(end),
                    (Some(_), Some(_)) => Some(!end),
                    _ => None,
                }
            }
            Expression::Load { pointer } => match function.expressions[pointer] {
                Expression::LocalVariable(own) if function.local_variables[own].name.is_none() => {
                    let held = |at| matches!(function.expressions[at], Expression::LocalVariable(to) if to == own);
                    let mut values = vec![];
                    stored(&function.body, &held, &mut values);
                    same(values.into_iter().map(is))
                }
                _ => None,
            },
            Expression::CallResult(own) => self.known.get(&own).copied(),
            _ => None,
        }
    }

    fn pruned(&self, function: &Function, block: Block) -> Block {
        let mut left = Block::new();
        for (mut one, span) in block.span_into_iter() {
            match &mut one {
                Statement::If {
                    condition,
                    accept,
                    reject,
                } => {
                    for side in [&mut *accept, &mut *reject] {
                        *side = self.pruned(function, mem::take(side));
                    }
                    if let Some(own) = self.is(function, *condition, DEEP) {
                        left.append(if own { accept } else { reject });
                        if left.last().is_some_and(ends) {
                            return left;
                        }
                        continue;
                    }
                }
                Statement::Block(inner) => *inner = self.pruned(function, mem::take(inner)),
                Statement::Loop {
                    body, continuing, ..
                } => {
                    for side in [body, continuing] {
                        *side = self.pruned(function, mem::take(side));
                    }
                }
                Statement::Switch { cases, .. } => {
                    for case in cases {
                        case.body = self.pruned(function, mem::take(&mut case.body));
                    }
                }
                _ => {}
            }
            left.push(one, span);
        }
        left
    }

    fn settle(&self, function: &mut Function) {
        for _ in 0..3 {
            let body = mem::take(&mut function.body);
            function.body = body.clone();
            function.body = self.pruned(function, body);
        }
        function.named_expressions.clear();
    }
}

fn ends(one: &Statement) -> bool {
    matches!(
        one,
        Statement::Return { .. } | Statement::Kill | Statement::Break | Statement::Continue
    )
}

fn same(mut values: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    let first = values.next()??;
    values.all(|own| own == Some(first)).then_some(first)
}

fn stored(
    block: &Block,
    held: &dyn Fn(Handle<Expression>) -> bool,
    to: &mut Vec<Handle<Expression>>,
) {
    for one in block {
        match one {
            Statement::Store { pointer, value } if held(*pointer) => to.push(*value),
            _ => inner(one).for_each(|block| stored(block, held, to)),
        }
    }
}

fn returned(block: &Block, to: &mut Vec<Option<Handle<Expression>>>) {
    for one in block {
        match one {
            Statement::Return { value } => to.push(*value),
            _ => inner(one).for_each(|block| returned(block, to)),
        }
    }
}

fn inner(one: &Statement) -> Box<dyn Iterator<Item = &Block> + '_> {
    match one {
        Statement::Block(inner) => Box::new([inner].into_iter()),
        Statement::If { accept, reject, .. } => Box::new([accept, reject].into_iter()),
        Statement::Loop {
            body, continuing, ..
        } => Box::new([body, continuing].into_iter()),
        Statement::Switch { cases, .. } => Box::new(cases.iter().map(|case| &case.body)),
        _ => Box::new([].into_iter()),
    }
}

fn settled(mut module: Module) -> Module {
    let mut settled = Settled {
        module: &module.clone(),
        known: BTreeMap::new(),
    };
    for (handle, function) in module.functions.iter_mut() {
        settled.settle(function);
        let mut values = vec![];
        returned(&function.body, &mut values);
        let is = |own: Option<_>| own.and_then(|at| settled.is(function, at, DEEP));
        let own = same(values.into_iter().map(is));
        if let Some(own) = own {
            settled.known.insert(handle, own);
        }
    }
    for entry in &mut module.entry_points {
        settled.settle(&mut entry.function);
    }
    compact(&mut module, KeepUnused::No);
    module
}

fn is_place(module: &Module, step: &EntryPoint, at: Handle<Expression>) -> bool {
    let (all, taken) = (&step.function.expressions, &step.function.arguments);
    let named = |binding: &Option<Binding>| {
        matches!(binding, Some(Binding::BuiltIn(BuiltIn::GlobalInvocationId)))
    };
    let whole = |at: Handle<Expression>| match all[at] {
        Expression::FunctionArgument(at) => named(&taken[at as usize].binding),
        Expression::AccessIndex { base, index } => match all[base] {
            Expression::FunctionArgument(at) => match &module.types[taken[at as usize].ty].inner {
                TypeInner::Struct { members, .. } => named(&members[index as usize].binding),
                _ => false,
            },
            _ => false,
        },
        _ => false,
    };
    match &all[at] {
        Expression::As { expr, .. } => is_place(module, step, *expr),
        Expression::Swizzle {
            vector,
            pattern: [SwizzleComponent::X, SwizzleComponent::Y, ..],
            ..
        } => whole(*vector),
        Expression::Compose { components, .. } => components.iter().enumerate().all(|(i, part)| {
            matches!(all[*part], Expression::AccessIndex { base, index } if index as usize == i && whole(base))
        }),
        _ => false,
    }
}

type Stores = Vec<(Handle<Expression>, Option<Handle<Expression>>)>;

fn painted(module: &Module, block: &Block, to: &mut Vec<Stores>) {
    let mut own = vec![];
    for one in block {
        match one {
            Statement::ImageStore {
                image, coordinate, ..
            } => own.push((*image, Some(*coordinate))),
            Statement::Call { function, .. } => {
                let mut far = vec![];
                painted(module, &module.functions[*function].body, &mut far);
                own.extend(far.iter().flatten().map(|(image, _)| (*image, None)));
            }
            _ => inner(one).for_each(|block| painted(module, block, to)),
        }
    }
    if !own.is_empty() {
        to.push(own);
    }
}

fn paints(module: &Module, step: &EntryPoint) -> Result<(), Fault> {
    let mut own = vec![];
    painted(module, &step.function.body, &mut own);
    let strange = |(_, at): &(_, Option<_>)| at.is_none_or(|at| !is_place(module, step, at));
    if own.iter().flatten().any(strange) {
        return Err("writes to another place of a picture than its own".into());
    }
    let whole = |(image, _): &(Handle<Expression>, _)| match step.function.expressions[*image] {
        Expression::GlobalVariable(own) => Some(own),
        _ => None,
    };
    let named = |stores: &Stores| -> BTreeSet<_> { stores.iter().map(whole).collect() };
    let mut sets = own.iter().map(named);
    let first = sets.next();
    if sets.any(|set| Some(&set) != first.as_ref()) {
        return Err("writes only some of its pictures at a time".into());
    }
    Ok(())
}

struct Counted<'a> {
    module: &'a Module,
    list: Handle<GlobalVariable>,
}

impl Counted<'_> {
    fn is_own(&self, function: &Function, mut at: Handle<Expression>) -> bool {
        loop {
            at = match function.expressions[at] {
                Expression::Access { base, .. } | Expression::AccessIndex { base, .. } => base,
                Expression::GlobalVariable(list) => return list == self.list,
                _ => return false,
            }
        }
    }

    fn wide(&self, function: &Function, value: Handle<Expression>) -> u32 {
        match function.expressions[value] {
            Expression::Compose { ty, .. } => match self.module.types[ty].inner {
                TypeInner::Vector { size, .. } => size as u32,
                _ => 1,
            },
            Expression::Splat { size, .. } => size as u32,
            _ => 1,
        }
    }

    fn number(&self, function: &Function, at: Handle<Expression>) -> Option<u32> {
        let mut found = &function.expressions[at];
        if let Expression::Constant(constant) = found {
            found = &self.module.global_expressions[self.module.constants[*constant].init];
        }
        match found {
            Expression::Literal(Literal::U32(number)) => Some(*number),
            Expression::Literal(Literal::I32(number)) => u32::try_from(*number).ok(),
            _ => None,
        }
    }

    fn below(&self, function: &Function, condition: Handle<Expression>) -> Option<u32> {
        let Expression::Binary { op, left, right } = function.expressions[condition] else {
            return None;
        };
        match op {
            BinaryOperator::Less => self.number(function, right),
            BinaryOperator::LogicalAnd => {
                let (left, right) = (self.below(function, left), self.below(function, right));
                left.into_iter().chain(right).min()
            }
            _ => None,
        }
    }

    fn times(&self, function: &Function, body: &Block, continuing: &Block) -> Option<u32> {
        let local = |at: Handle<Expression>| match function.expressions[at] {
            Expression::LocalVariable(own) => Some(own),
            _ => None,
        };
        let stop = body.iter().find_map(|one| match one {
            Statement::If {
                condition, reject, ..
            } if matches!(reject.last(), Some(Statement::Break)) => Some(*condition),
            _ => None,
        })?;
        let kept = || {
            let Expression::Load { pointer } = function.expressions[stop] else {
                return None;
            };
            let goal = local(pointer)?;
            body.iter().find_map(|one| match one {
                Statement::If {
                    condition, accept, ..
                } if stores(accept, &|to| local(to) == Some(goal)) => {
                    self.below(function, *condition)
                }
                _ => None,
            })
        };
        let most = self.below(function, stop).or_else(kept)?;
        let step = continuing.iter().find_map(|one| match one {
            Statement::Store { value, .. } => match function.expressions[*value] {
                Expression::Binary {
                    op: BinaryOperator::Add,
                    right,
                    ..
                } => self.number(function, right),
                _ => None,
            },
            _ => None,
        })?;
        Some(most.div_ceil(step.max(1)))
    }

    fn writes(&self, function: &Function, block: &Block) -> Option<u32> {
        let counts = block.iter().map(|one| match one {
            Statement::Store { pointer, value } if self.is_own(function, *pointer) => {
                Some(self.wide(function, *value))
            }
            Statement::Block(inner) => self.writes(function, inner),
            Statement::If { accept, reject, .. } => {
                let (accept, reject) =
                    (self.writes(function, accept), self.writes(function, reject));
                Some(accept?.max(reject?))
            }
            Statement::Switch { cases, .. } => {
                let cases = cases.iter().map(|case| self.writes(function, &case.body));
                Some(cases.collect::<Option<Vec<_>>>()?.into_iter().max()?)
            }
            Statement::Loop {
                body, continuing, ..
            } => match self.writes(function, body)? {
                0 => Some(0),
                inner => Some(inner * self.times(function, body, continuing)?),
            },
            Statement::Call { function, .. } => {
                let inner = &self.module.functions[*function];
                self.writes(inner, &inner.body)
            }
            _ => Some(0),
        });
        counts.sum()
    }
}

fn stores(block: &Block, held: &dyn Fn(Handle<Expression>) -> bool) -> bool {
    block.iter().any(|one| match one {
        Statement::Store { pointer, .. } => held(*pointer),
        Statement::Block(inner) => stores(inner, held),
        _ => false,
    })
}

fn unblocked(text: &str, own: &str, with: &str) -> Result<String, Fault> {
    let block = pattern(r"(?:layout\(std430\) )?(?:readonly )?buffer \w+ \{[^}]*\}[^;]*;\n");
    let mut blocks = block.find_iter(text).map(|found| found.range());
    let range = blocks.find(|range| text[range.clone()].contains(own));
    let mut text = text.to_owned();
    text.replace_range(range.ok_or("no block of a list")?, with);
    Ok(text)
}

fn wrapped(text: &str, name: &str, before: &str, after: &str) -> String {
    let text = text.replace(MAIN, &format!("void {name}() {{"));
    format!("{text}{MAIN}\n{before}  {name}();\n{after}}}\n")
}

struct Work<'a> {
    module: &'a Module,
    entry: &'a Function,
    helpers: String,
    made: Turned,
}

impl Work<'_> {
    fn written(
        &mut self,
        place: Place,
        list: Handle<GlobalVariable>,
        (base, stride): (Handle<Type>, u32),
    ) -> Result<(), Fault> {
        let (module, own, ty) = (self.module, &place.name, named(self.module, base));
        let (wide, scalar) = match module.types[base].inner {
            TypeInner::Scalar(scalar) => (1, scalar),
            TypeInner::Vector { size, scalar } if stride == 4 * size as u32 => {
                (size as u32, scalar)
            }
            TypeInner::Atomic(_) => return Err("atomic writes need WebGPU".into()),
            _ => return Err(format!("{WRITES} of {ty}")),
        };
        let (one, word) = match scalar.kind {
            ScalarKind::Float => ("float", "floatBitsToUint(value)"),
            ScalarKind::Sint => ("int", "uint(value)"),
            _ => ("uint", "value"),
        };
        let mut text = unblocked(&self.made.text, own, "")?;
        let _ = writeln!(
            self.helpers,
            "void {own}_put(uint at, {one} value) {{\n#ifdef GEMMA_PUTS_{own}\n  if (gemma_puts++ == gemma_wanted) {{ gemma_put = {word}; gemma_place = at; }}\n#endif\n}}"
        );
        if wide > 1 {
            let puts: String = (0..wide)
                .map(|k| format!(" {own}_put({wide}u * at + {k}u, value[{k}]);"))
                .collect();
            let _ = writeln!(
                self.helpers,
                "void {own}_put(uint at, {ty} value) {{{puts} }}"
            );
            let single = format!(r"{own}\[(.+)\]\.([xyzw]) = (.+);\n");
            text = swapped(&text, &single, |found: &Captures| {
                let k = "xyzw".find(&found[2]).unwrap();
                format!(
                    "{own}_put({wide}u * uint({}) + {k}u, {});\n",
                    &found[1], &found[3]
                )
            });
        }
        let whole = format!(r"{own}\[(.+)\] = (.+);\n");
        text = swapped(&text, &whole, format!("{own}_put(uint($1), $2);\n"));
        if text.contains(&format!("{own}[")) {
            return Err("reads what it wrote".into());
        }
        self.made.text = text;
        let each = Counted { module, list }.writes(self.entry, &self.entry.body);
        let each = each.ok_or("an unknown number of writes")?;
        self.made.writes.push(Written { place, each });
        Ok(())
    }

    fn listed(&mut self, place: Place, ty: Handle<Type>) -> Result<(), Fault> {
        let (module, own) = (self.module, place.name.clone());
        let (mut start, mut stride, mut call, mut row) = (0, 16, own.clone(), None);
        let mut firsts = &[][..];
        match &module.types[ty].inner {
            TypeInner::Array {
                base, stride: step, ..
            } => (row, stride) = (Some(*base), *step),
            TypeInner::Struct { members, .. } => {
                let (last, others) = members.split_last().ok_or("an empty list")?;
                if let TypeInner::Array {
                    base,
                    size: ArraySize::Dynamic,
                    stride: step,
                } = module.types[last.ty].inner
                {
                    (start, stride, row) = (last.offset, step, Some(base));
                    call = format!("{own}.{}", last.name.as_deref().unwrap_or_default());
                    firsts = others;
                }
            }
            _ => {}
        }
        let sheet = format!("uniform highp usampler2D {own};\nuniform uint {own}_many;\n");
        let mut text = unblocked(&self.made.text, &own, "")?;
        let _ = writeln!(
            self.helpers,
            "{sheet}uvec4 {own}_row(uint at) {{ return texelFetch({own}, ivec2(int(at & 4095u), int(at >> 12u)), 0); }}"
        );
        for member in firsts {
            let name = member.name.as_deref().unwrap_or_default();
            let (ty, value) = (
                named(module, member.ty),
                loaded(module, member.ty, &own, member.offset)?,
            );
            let _ = writeln!(
                self.helpers,
                "{ty} {own}_{name}() {{ uint at = 0u; return {value}; }}"
            );
            text = swapped(
                &text,
                &format!(r"\b{own}\.{name}\b"),
                format!("{own}_{name}()"),
            );
        }
        let kind = named(module, row.unwrap_or(ty));
        if let Some(base) = row {
            let value = match module.types[base].inner {
                TypeInner::Vector { scalar, .. } if stride == 8 => {
                    let half = |sides| format!("{own}_row(at >> 1u).{sides}");
                    let pair = format!("((at & 1u) == 0u ? {} : {})", half("xy"), half("zw"));
                    read(scalar, &pair)
                }
                TypeInner::Scalar(scalar) if stride == 4 => {
                    read(scalar, &format!("{own}_row(at >> 2u)[at & 3u]"))
                }
                _ if stride < 16 || start % 16 > 0 => {
                    return Err(format!("a list with steps of {stride}"));
                }
                _ => loaded(module, base, &own, 0)?,
            };
            let step = if stride < 16 {
                String::new()
            } else {
                format!("at = {}u + at * {}u; ", start / 16, stride / 16)
            };
            let _ = writeln!(
                self.helpers,
                "{kind} {own}_at(uint at) {{ {step}return {value}; }}"
            );
            text = text.replace(&format!("{call}.length()"), &format!("{own}_many"));
            text = calls(&text, &format!("{call}["), &mut |inside| {
                format!("{own}_at(uint({inside}))")
            });
        } else {
            let value = loaded(module, ty, &own, 0)?;
            let _ = writeln!(
                self.helpers,
                "{kind} {own}_all() {{ uint at = 0u; return {value}; }}"
            );
            text = swapped(&text, &format!(r"\b{own}\b"), format!("{own}_all()"));
        }
        self.made.text = text;
        self.made.lists.push(List {
            place,
            start,
            stride,
        });
        Ok(())
    }

    fn stored(&mut self, place: Place) -> Result<(), Fault> {
        let own = &place.name;
        let line = format!(r"(?:layout\([^)]*\) )?(?:writeonly )?uniform highp image2D {own};\n");
        let at = self.made.images.len();
        let output = format!("layout(location = {at}) out highp vec4 {own};\n");
        let text = swapped(&self.made.text, &line, output);
        let text = calls(&text, "imageStore(", &mut |inside| {
            let words = parts(inside);
            if words[0].trim() == own {
                format!("{own} = ({}), gemma_stored = true", words[2..].join(","))
            } else {
                format!("imageStore({inside})")
            }
        });
        self.made.text = text.replace(&format!("imageSize({own})"), "gemma_room");
        self.made.images.push(place);
        Ok(())
    }

    fn finished(mut self, stage: ShaderStage) -> Result<Turned, Fault> {
        let heads = r"(?m)^(?:#version.*|precision .*|layout\(local_size.*|#extension .*)\n";
        let vertex = stage == ShaderStage::Vertex;
        let mut text = swapped(&self.made.text, heads, "");
        let between = if vertex { "out" } else { "in" };
        let vary = format!(
            r"(?m)^layout\(location = \d+\) ((?:flat |smooth |noperspective )?(?:centroid )?{between} )"
        );
        text = swapped(&text, &vary, "$1");
        let first = pattern(r"(?m)^\w[\w ]* \w+\([^;]*\) \{$");
        let first = first.find(&text).map_or(0, |found| found.start());
        text.insert_str(first, &self.helpers);
        text = text.replace("bitCount(", "gemma_bits(");
        if vertex {
            let place = r"(?m)^( *)(gl_Position = .*;)$";
            let turned =
                "${1}${2}\n${1}gl_Position.yz = vec2(-gl_Position.y, GEMMA_Z(gl_Position));";
            text = swapped(&text, place, turned);
        }
        let mut head: String = ["float", "int", "sampler2D", "sampler2DArray"]
            .into_iter()
            .chain(["sampler2DShadow", "sampler2DArrayShadow", "usampler2D"])
            .map(|kind| format!("precision highp {kind};\n"))
            .collect();
        if stage == ShaderStage::Compute {
            match (self.made.images.is_empty(), self.made.writes.is_empty()) {
                (false, true) => {
                    head += "uniform ivec2 gemma_room;\nbool gemma_stored = false;\n#define gl_GlobalInvocationID uvec3(gl_FragCoord.xy, 0u)\n";
                    text = wrapped(&text, "gemma_step", "", "  if (!gemma_stored) discard;\n");
                }
                (true, false) if self.made.room[1] > 1 => {
                    return Err(format!("{WRITES} in rows and columns"));
                }
                (true, false) => {
                    head += POINTS;
                    let before =
                        "  gemma_wanted = uint(gl_VertexID) % gemma_each;\n  gemma_put = 0u;\n";
                    text = wrapped(&text, "gemma_step", before, POINT);
                }
                _ => return Err("steps that write pictures and lists".into()),
            }
        }
        let color = pattern(r"layout\(location = 0\) out vec4 (\w+);");
        let color = color.captures(&text).map(|found| found[1].to_owned());
        let mask = r"gl_SampleMask(?:\[0\])? = (.*);";
        self.made.masked = pattern(mask).is_match(&text);
        if self.made.masked {
            head += "int gemma_mask;\nuniform float gemma_whole;\n";
            if color.is_none() {
                head += "layout(location = 0) out vec4 gemma_color;\n";
            }
            let color = color.as_deref().unwrap_or("gemma_color");
            let after = format!(
                "  float share = 0.25 * float(gemma_bits(uint(gemma_mask) & 15u));\n  if (share == 0.0) discard;\n  {color}.a = mix(share, 1.0, gemma_whole);\n"
            );
            text = swapped(&text, mask, "gemma_mask = int($1);");
            text = wrapped(&text, "gemma_covered", "", &after);
        }
        if text.contains("gemma_bits(") {
            head += BITS;
        }
        let sampled = self.made.textures.iter();
        let sampled = sampled.filter(|texture| texture.sampler.is_some());
        let kinds: BTreeSet<_> = sampled
            .clone()
            .map(|texture| (texture.arrayed, texture.depth))
            .collect();
        if let (ShaderStage::Fragment, Some(color)) = (stage, color)
            && kinds.len() > 1
        {
            head += "uniform float gemma_never;\n";
            let uses: String = sampled
                .map(|texture| {
                    let size = 2 + u8::from(texture.arrayed) + u8::from(texture.depth);
                    let part = if texture.depth { "" } else { ".x" };
                    let name = &texture.place.name;
                    format!("    {color}.x += texture({name}, vec{size}(0)){part};\n")
                })
                .collect();
            let after = format!("  if (gemma_never > 0.0) {{\n{uses}  }}\n");
            text = wrapped(&text, "gemma_drawn", "", &after);
        }
        let mut left = [
            " buffer ",
            "image2D",
            "imageStore",
            "atomic",
            "gl_SampleMaskIn",
        ]
        .into_iter();
        if let Some(left) = left.find(|left| text.contains(left)) {
            return Err(format!("{left} is left"));
        }
        self.made.text = head + &swapped(&text, r"\n\s+", "\n");
        Ok(self.made)
    }
}

fn turned(
    code: &str,
    stage: ShaderStage,
    entry: &str,
    constants: &Map<String, Value>,
) -> Result<Turned, Fault> {
    let code = eased(code);
    let module = wgsl::parse_str(&code).map_err(|error| error.emit_to_string(&code))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .map_err(|error| error.emit_to_string(&code))?;
    let number = |value: &Value| match value {
        Value::Bool(value) => f64::from(u8::from(*value)),
        value => value.as_f64().unwrap_or_default(),
    };
    let constants = constants.iter();
    let constants = constants.map(|(name, value)| (name.clone(), number(value)));
    let constants = constants.collect();
    let (module, _) = process_overrides(&module, &info, Some((stage, entry)), &constants)
        .map_err(|error| error.to_string())?;
    let module = settled(module.into_owned());
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .map_err(|error| error.to_string())?;
    let options = glsl::Options {
        version: glsl::Version::Embedded {
            version: 310,
            is_webgl: false,
        },
        writer_flags: glsl::WriterFlags::empty(),
        ..Default::default()
    };
    let pipeline = glsl::PipelineOptions {
        shader_stage: stage,
        entry_point: entry.into(),
        multiview: None,
    };
    let (mut text, bounds) = (String::new(), BoundsCheckPolicies::default());
    let seen = glsl::Writer::new(&mut text, &module, &info, &options, &pipeline, bounds)
        .and_then(|mut writer| writer.write())
        .map_err(|error| error.to_string())?;

    let is_own = |own: &EntryPoint| own.name == entry && own.stage == stage;
    let at = module.entry_points.iter().position(is_own);
    let at = at.ok_or("no such step")?;
    let step = &module.entry_points[at];
    paints(&module, step)?;
    let tail = match stage {
        ShaderStage::Vertex => "vs",
        ShaderStage::Fragment => "fs",
        _ => "cs",
    };
    let mut work = Work {
        module: &module,
        entry: &step.function,
        helpers: String::new(),
        made: Turned {
            text,
            room: [step.workgroup_size[0], step.workgroup_size[1]],
            ..Turned::default()
        },
    };
    for (handle, global) in module.global_variables.iter() {
        let Some(binding) = &global.binding else {
            continue;
        };
        if info.get_entry_point(at)[handle].is_empty() {
            continue;
        }
        let (group, binding) = (binding.group, binding.binding);
        let name = format!("_group_{group}_binding_{binding}_{tail}");
        let mut place = Place {
            name,
            group,
            binding,
        };
        match (&global.space, &module.types[global.ty].inner) {
            (AddressSpace::Uniform, _) => {
                if !is_standard(&module, global.ty) {
                    return Err("a block that is laid out otherwise".into());
                }
                let name = seen.uniforms.get(&handle);
                place.name = name.ok_or("a block without a name")?.clone();
                work.made.blocks.push(place);
            }
            (AddressSpace::Storage { access }, inner) if access.contains(StorageAccess::STORE) => {
                let TypeInner::Array { base, stride, .. } = inner else {
                    return Err("writes a value".into());
                };
                work.written(place, handle, (*base, *stride))?;
            }
            (AddressSpace::Storage { .. }, _) => work.listed(place, global.ty)?,
            (
                _,
                TypeInner::Image {
                    class: ImageClass::Storage { .. },
                    ..
                },
            ) => work.stored(place)?,
            (_, TypeInner::Image { arrayed, class, .. }) => {
                let known = seen.texture_mapping.get(&place.name);
                let sampler = known.ok_or("a picture nothing reads")?.sampler;
                let sampler = sampler.and_then(|own| module.global_variables[own].binding.as_ref());
                place.binding %= SPARE;
                work.made.textures.push(Texture {
                    place,
                    sampler: sampler.map(|own| (own.group, own.binding)),
                    plain: binding / SPARE == 1,
                    arrayed: *arrayed,
                    depth: matches!(class, ImageClass::Depth { .. }),
                });
            }
            (_, TypeInner::Sampler { .. }) => {}
            (space, _) => return Err(format!("something in {space:?}")),
        }
    }
    let many = work.made.lists.len() + work.made.textures.len();
    if many > MOST {
        return Err(format!("reads {many} pictures and lists at once"));
    }
    work.finished(stage)
}

fn mark(code: &str) -> String {
    let (mut mark, mut many) = (0x811c_9dc5_u32, 0);
    for unit in code.encode_utf16() {
        mark = (mark ^ u32::from(unit)).wrapping_mul(0x0100_0193);
        many += 1;
    }
    format!("{mark:x}-{many}")
}

pub fn words(noted: &Noted) -> Result<(Value, BTreeSet<Fault>), Fault> {
    let mut asked: BTreeMap<(usize, &str, String, String), Map<String, Value>> = BTreeMap::new();
    let (mut words, mut lines, mut steps) = (Map::new(), IndexSet::new(), IndexMap::new());
    let told = |constants: &Map<String, Value>| Value::Object(constants.clone()).to_string();
    for (_, pipe) in &noted.pipes {
        for (kind, step) in [
            ("vertex", &pipe.vertex),
            ("fragment", &pipe.fragment),
            ("compute", &pipe.compute),
        ] {
            if let Some(step) = step {
                let constants = step.constants.clone();
                let key = (step.module, kind, step.entry.clone(), told(&constants));
                asked.insert(key, constants);
            }
        }
    }
    let mut given: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    for ((at, ..), constants) in &asked {
        let names = constants.keys().map(String::as_str);
        given.entry(*at).or_default().extend(names);
    }
    let (mut spare, mut lost) = (BTreeMap::new(), BTreeSet::new());
    let entries = pattern(r"@(vertex|fragment|compute)[^{;]*?\bfn (\w+)");
    let choice = pattern(r"override (\w+): bool");
    for (at, code) in noted.codes.iter().enumerate() {
        let names = given.get(&at);
        let choices = choice.captures_iter(code).map(|own| own[1].to_owned());
        let choices: Vec<_> = choices
            .filter(|name| names.is_none_or(|names| names.contains(&**name)))
            .collect();
        if choices.len() > SWITCHES {
            let fault = format!("A shader has more than {SWITCHES} switches");
            if names.is_some() {
                return Err(fault);
            }
            lost.insert(fault);
            continue;
        }
        for found in entries.captures_iter(code) {
            let kind = ["vertex", "fragment", "compute"].into_iter();
            let kind = kind.into_iter().find(|kind| *kind == &found[1]).unwrap();
            for pick in 0..1u32 << choices.len() {
                let own = choices.iter().enumerate();
                let own = own.map(|(k, name)| (name.clone(), json!(pick >> k & 1)));
                let own: Map<_, _> = own.collect();
                let key = (at, kind, found[2].to_owned(), told(&own));
                if !asked.contains_key(&key) {
                    spare.insert(key, own);
                }
            }
        }
    }
    let all = asked.into_iter().map(|own| (own, true));
    for (((at, kind, entry, told), constants), needed) in
        all.chain(spare.into_iter().map(|own| (own, false)))
    {
        let code = noted.codes.get(at).ok_or("no such code")?;
        let stage = match kind {
            "vertex" => ShaderStage::Vertex,
            "fragment" => ShaderStage::Fragment,
            _ => ShaderStage::Compute,
        };
        match turned(code, stage, &entry, &constants) {
            Ok(made) => {
                let key = format!("{} {kind} {entry} {told}", mark(code));
                let text = made
                    .text
                    .lines()
                    .map(|line| lines.insert_full(line.to_owned()).0);
                let text: Vec<_> = text.collect();
                let mut made = json!(made);
                made["text"] = json!(text);
                let next = steps.entry(made.to_string());
                words.insert(key, json!(next.index()));
                next.or_insert(made);
            }
            Err(fault) if needed => return Err(format!("{entry}: {fault}")),
            Err(fault) if kind == "fragment" && fault.starts_with(WRITES) => {}
            Err(fault) => {
                lost.insert(format!("{entry}: {fault}"));
            }
        }
    }
    let steps: Vec<_> = steps.into_values().collect();
    let words = json!({ "lines": lines, "steps": steps, "words": words });
    Ok((words, lost))
}
