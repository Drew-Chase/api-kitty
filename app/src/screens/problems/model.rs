use kitten_spec::{Fix, Pointer, Problem, Severity};

const DEEPEST_STEPS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Show {
    #[default]
    All,
    Errors,
    Warnings,
}

impl Show {
    pub const ALL: [Self; 3] = [Self::All, Self::Errors, Self::Warnings];

    fn allows(self, severity: Severity) -> bool {
        match self {
            Self::All => true,
            Self::Errors => severity == Severity::Error,
            Self::Warnings => severity == Severity::Warning,
        }
    }

    pub fn label(self, counts: Counts) -> String {
        match self {
            Self::All => format!("All {}", counts.errors + counts.warnings),
            Self::Errors => format!("Errors {}", counts.errors),
            Self::Warnings => format!("Warnings {}", counts.warnings),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub errors: usize,
    pub warnings: usize,
}

impl Counts {
    pub fn of(problems: &[Problem]) -> Self {
        let errors = problems.iter().filter(|problem| problem.severity == Severity::Error);
        let errors = errors.count();
        Self {
            errors,
            warnings: problems.len() - errors,
        }
    }
}

pub fn matching(problems: &[Problem], show: Show, filter: &str) -> Vec<usize> {
    let filter = filter.trim().to_lowercase();
    let found = problems.iter().enumerate().filter(|(_, problem)| {
        show.allows(problem.severity)
            && (filter.is_empty()
                || problem.message.to_lowercase().contains(&filter)
                || place(&problem.pointer).to_lowercase().contains(&filter))
    });
    found.map(|(index, _)| index).collect()
}

pub fn place(pointer: &Pointer) -> String {
    let segments = pointer.segments();
    let skipped = segments.len().saturating_sub(DEEPEST_STEPS);
    let start = if skipped > 0 { "… › " } else { "" };
    format!("{start}{}", segments[skipped..].join(" › "))
}

pub fn is_addition(fix: &Fix) -> bool {
    fix.label.starts_with("Add")
}

#[cfg(test)]
#[path = "../../../tests/screens/problems/model.rs"]
mod tests;
