//! Static Makefile discovery. Never evaluate the file or expand variables to find targets.

/// One entry per rule, anchored to the first physical line of its logical line.
pub(crate) fn make_rules(text: &str) -> Vec<(usize, Vec<String>)> {
    let mut rules = Vec::new();
    let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines().enumerate();
    let mut joined = String::new();
    let mut defines = 0usize;
    let mut recipe_prefix = '\t';
    while let Some((row, mut line)) = lines.next() {
        // Consume continuations even in recipes and comments: a following physical
        // line that looks like a rule still belongs to the previous logical line.
        let recipe = line.starts_with(recipe_prefix);
        joined.clear();
        while line.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1 {
            if !recipe {
                joined.push_str(&line[..line.len() - 1]);
                joined.push(' ');
            }
            line = lines.next().map_or("", |(_, next)| next);
        }
        if recipe {
            continue;
        }
        let line = if joined.is_empty() {
            line
        } else {
            joined.push_str(line);
            joined.as_str()
        };
        let line = line.split_once('#').map_or(line, |(code, _)| code).trim();
        let mut words = unmodified_words(line);
        match words.next() {
            Some("define") if words.next().is_some_and(|name| !name.contains('=')) => {
                defines += 1;
                continue;
            }
            Some("endef") if defines > 0 => {
                defines -= 1;
                continue;
            }
            Some("include" | "-include" | "sinclude" | "vpath" | "ifeq" | "ifneq" | "ifdef" | "ifndef" | "else") => continue,
            _ if defines > 0 => continue,
            _ => {}
        }
        if let Some(assignment) = line.strip_prefix(".RECIPEPREFIX")
            && let Some((op, value)) = assignment.split_once('=')
            && matches!(op.trim(), "" | ":" | "::" | ":::")
        {
            recipe_prefix = value.trim_start().chars().next().unwrap_or('\t');
            continue;
        }
        let Some((head, rest)) = line.split_once(':') else { continue };
        // Don't turn the tail of an escaped file name or an expansion into
        // a separate target, nor the drive letter in a Windows path into a rule.
        if head.contains(['=', '$', ';', '\\'])
            || (head.len() == 1 && rest.starts_with(['/', '\\']))
            || rest.trim_start_matches(':').starts_with('=')
            || target_assignment(rest)
        {
            continue;
        }
        // Grouped rules use &: or &:: instead of : or ::.
        let head = head.strip_suffix('&').unwrap_or(head);
        let mut names = Vec::new();
        for name in head.split_ascii_whitespace() {
            if literal_target(name) && !names.iter().any(|seen| seen == name) {
                names.push(name.to_owned());
            }
        }
        if !names.is_empty() {
            rules.push((row, names));
        }
    }
    rules
}

fn unmodified_words(line: &str) -> impl Iterator<Item = &str> {
    line.split_ascii_whitespace().skip_while(|word| matches!(*word, "override" | "export" | "private"))
}

/// A target-specific variable declaration is not a rule. Assignments in an
/// inline recipe or a prerequisite's substitution reference don't count.
fn target_assignment(rest: &str) -> bool {
    let Some((left, _)) = rest.split_once('=') else { return false };
    let name = left.trim_start_matches(':').trim_end_matches([':', '+', '?', '!']);
    let mut words = unmodified_words(name);
    words.next().is_some_and(|word| !word.contains([';', '$', ':'])) && words.next().is_none()
}

/// Only offer literal names that can also be used directly by the Make task
/// selector. Exclude special targets, suffix rules, patterns and command options.
pub(super) fn literal_target(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['-', '@'])
        && (!name.starts_with('.') || name.starts_with("./") || name.starts_with("../"))
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '+' | '@'))
}

#[cfg(test)]
mod tests {
    use super::make_rules;

    #[test]
    fn explicit_rules_keep_their_lines_and_order() {
        let text = "\u{feff}.PHONY: build test\r\n  build test build &: input\r\n\t@echo done: yes\r\n\
                    bin/app.exe:: deps\r\ncheck: ; echo A=B\r\nbuild: $(SRC:.c=.o)\r\n";
        assert_eq!(make_rules(text), [
            (1, vec!["build".to_owned(), "test".to_owned()]),
            (3, vec!["bin/app.exe".to_owned()]),
            (4, vec!["check".to_owned()]),
            (5, vec!["build".to_owned()]),
        ]);
    }

    #[test]
    fn continuations_belong_to_the_first_line_even_outside_rules() {
        let text = "# note \\\nnot-a-rule:\nLIST = \\\nnot-a-rule:\nbuild \\\n dev: \\\nnot-a-rule:\n\tcmd \\\nnot-a-rule:\nrun:\n";
        assert_eq!(make_rules(text), [
            (4, vec!["build".to_owned(), "dev".to_owned()]),
            (9, vec!["run".to_owned()]),
        ]);
    }

    #[test]
    fn unsupported_file_names_do_not_leave_partial_targets() {
        assert_eq!(make_rules("C:\\build\\app.exe:\nmy\\ file:\napp:\n"), [(2, vec!["app".to_owned()])]);
    }

    #[test]
    fn variables_templates_and_recipes_do_not_create_targets() {
        let text = r#"A := value
B ::= value
C :::= value
D += C:\work
foo: private FLAGS += -v
include C:\build.mk
%.o: %.c
$(TARGET):
comment # hidden:
override define outer
inner:
define nested
hidden:
endef
still-hidden:
endef
.RECIPEPREFIX := >
real:
>echo message: ignored
"#;
        assert_eq!(make_rules(text), [(17, vec!["real".to_owned()])]);
    }
}
