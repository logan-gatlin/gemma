use super::*;
use naga::common::wgsl::TypeContext;
use naga::valid::{Capabilities, FunctionError, ValidationError, ValidationFlags, Validator};
use std::error::Error;

impl Draft {
    pub fn with_validation(
        mut self,
        validation: Option<Arc<Validation>>,
        cx: &mut Context<Self>,
    ) -> Self {
        self.validation = validation;
        self.check_wgsl(cx);
        self
    }

    pub(super) fn check_wgsl(&mut self, cx: &mut Context<Self>) {
        if self.buffer.language != Language::Wgsl {
            return;
        }
        let text = self.buffer.text.clone();
        let validation = self.validation.clone();
        let revision = self.buffer.revision;
        self.checking_wgsl = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(180))
                .await;
            let error = cx
                .background_spawn(async move { check(&text.to_string(), validation.as_deref()) })
                .await;
            let _ = this.update(cx, |draft, cx| {
                if draft.buffer.revision == revision {
                    draft.error = error;
                    draft.checking_wgsl = None;
                    cx.notify();
                }
            });
        }));
    }
}

pub(super) fn check(text: &str, validation: Option<&Validation>) -> Option<Diagnostic> {
    if text.trim().is_empty() {
        return None;
    }
    let mut source = text.to_owned();
    if let Some(context) = validation {
        source.push('\n');
        source.push_str(&context.suffix);
    }
    let diagnostic = |summary: String, full: String, offset: Option<usize>| {
        if let Some(context) = validation
            && offset.is_some_and(|pos| pos > text.len())
        {
            return Diagnostic {
                summary: format!("{} — {summary}", context.hint),
                full: format!("{}\n{full}", context.hint),
                offset: None,
            };
        }
        Diagnostic {
            summary,
            full,
            offset,
        }
    };
    let module = match naga::front::wgsl::parse_str(&source) {
        Ok(module) => module,
        Err(error) => {
            let offset = error
                .labels()
                .find_map(|(span, _)| span.to_range().map(|r| r.start));
            if offset.is_some_and(|pos| pos > text.len())
                && let Err(incomplete) = naga::front::wgsl::parse_str(text)
                && incomplete
                    .labels()
                    .any(|(span, _)| span.to_range().is_some_and(|r| r.start == text.len()))
            {
                return Some(diagnostic(
                    incomplete.message().into(),
                    incomplete.emit_to_string(text),
                    Some(text.len()),
                ));
            }
            return Some(diagnostic(
                error.message().into(),
                error.emit_to_string(&source),
                offset,
            ));
        }
    };
    let error = Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .err()?;
    let offset = error
        .spans()
        .filter_map(|(span, _)| span.to_range().map(|r| r.start))
        .last();
    let mut cause: &dyn Error = &error;
    while let Some(inner) = cause.source() {
        cause = inner;
    }
    let summary = match error.as_inner() {
        ValidationError::Function {
            handle,
            name,
            source: FunctionError::InvalidReturnType { .. },
            ..
        } => {
            if let Some(result) = &module.functions[*handle].result {
                format!(
                    "`{name}` must return {}",
                    module.types.type_to_string(result.ty)
                )
            } else {
                format!("`{name}` cannot return a value")
            }
        }
        _ => cause.to_string(),
    };
    Some(diagnostic(summary, error.emit_to_string(&source), offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wgsl_checks_the_call_and_points_at_user_code_in_bytes() {
        let context = Validation {
            suffix: "struct Sample { value: f32 }\n@compute @workgroup_size(1) fn test() { let x: f32 = readSample(Sample()); }".into(),
            hint: "Expected readSample(Sample) -> f32".into(),
        };
        let run = |source| check(source, Some(&context));
        assert!(run("fn readSample(s: Sample) -> f32 { return s.value; }").is_none());
        assert!(run("  ").is_none());
        let bad = "// α\nfn readSample(s: Sample) -> f32 { return s.typo; }";
        assert_eq!(run(bad).unwrap().offset, bad.find("typo"));
        let bad_return = run("fn readSample(s: Sample) -> f32 { return true; }").unwrap();
        assert_eq!(bad_return.summary, "expected `f32`, found `bool`");
        let no_return = run("fn readSample(s: Sample) -> f32 { return; }").unwrap();
        assert!(no_return.summary.contains("must return f32"));
        let partial = "fn readSample(s: Sample) -> f32 { return s.value;";
        let error = run(partial).unwrap();
        assert_eq!(error.offset, Some(partial.len()), "{}", error.full);
        let wrong = run("fn readSample() -> bool { return true; }").unwrap();
        assert!(wrong.summary.contains(&context.hint), "{}", wrong.full);
        assert!(wrong.offset.is_none());
    }
}
