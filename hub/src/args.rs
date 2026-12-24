//! The arguments of the commands that scripts use.

#[derive(Debug, Default, PartialEq)]
pub struct Args {
    pub words: Vec<String>,
    options: Vec<(String, String)>,
    switches: Vec<String>,
}

impl Args {
    /// `options` take a value, `switches` do not. After `--` everything is a word.
    pub fn parse(args: &[String], options: &[&str], switches: &[&str]) -> Result<Self, String> {
        let mut parsed = Args::default();
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            if arg == "--" {
                parsed.words.extend(rest.by_ref().cloned());
            } else if switches.contains(&arg.as_str()) {
                parsed.switches.push(arg.clone());
            } else if options.contains(&arg.as_str()) {
                let value = rest.next().ok_or_else(|| format!("{arg} needs a value"))?;
                parsed.options.push((arg.clone(), value.clone()));
            } else if arg.starts_with("--") {
                return Err(format!("unknown option {arg}"));
            } else {
                parsed.words.push(arg.clone());
            }
        }
        Ok(parsed)
    }

    pub fn has(&self, switch: &str) -> bool {
        self.switches.iter().any(|each| each == switch)
    }

    pub fn option(&self, name: &str) -> Option<String> {
        self.options.iter().rev().find(|(each, _)| each == name).map(|(_, value)| value.clone())
    }

    /// `--options a,b` or, for choices that have commas, `--options a --options "b, c"`.
    pub fn choices(&self, name: &str) -> Vec<String> {
        let given: Vec<&str> = self.options.iter().filter(|(each, _)| each == name).map(|(_, value)| value.as_str()).collect();
        let choices = if let [only] = given[..] { only.split(',').collect() } else { given };
        choices.into_iter().map(str::trim).filter(|choice| !choice.is_empty()).map(str::to_string).collect()
    }

    /// The words as one text, or an error when there is none.
    pub fn text(&self, what: &str) -> Result<String, String> {
        Some(self.words.join(" ")).filter(|text| !text.trim().is_empty()).ok_or_else(|| format!("missing {what}"))
    }
}

/// "90", "90s", "10m" or "2h", in seconds.
pub fn seconds(text: &str) -> Result<u64, String> {
    let (number, unit) = match text.char_indices().last() {
        Some((at, 's')) => (&text[..at], 1),
        Some((at, 'm')) => (&text[..at], 60),
        Some((at, 'h')) => (&text[..at], 60 * 60),
        _ => (text, 1),
    };
    let number: Option<u64> = number.parse().ok();
    number.and_then(|number| number.checked_mul(unit)).filter(|secs| *secs > 0).ok_or_else(|| format!("{text:?} is not a duration"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &[&str]) -> Result<Args, String> {
        let line: Vec<String> = line.iter().map(|arg| arg.to_string()).collect();
        Args::parse(&line, &["--from", "--options"], &["--error"])
    }

    #[test]
    fn reads_words_options_and_switches() {
        let args = parse(&["deploy", "--error", "--from", "ci", "done", "--", "--error?"]).unwrap();
        assert_eq!(args.text("text").unwrap(), "deploy done --error?");
        assert_eq!((args.has("--error"), args.option("--from").as_deref()), (true, Some("ci")));
        assert_eq!(parse(&["--options", "yes, no,"]).unwrap().choices("--options"), ["yes", "no"]);
        assert_eq!(parse(&["--options", "a, b", "--options", "c"]).unwrap().choices("--options"), ["a, b", "c"]);
        assert!(parse(&["--from"]).is_err());
        assert!(parse(&["--form", "x"]).is_err());
        assert!(parse(&["--error"]).unwrap().text("text").is_err());
    }

    #[test]
    fn reads_durations() {
        assert_eq!((seconds("90"), seconds("10m"), seconds("2h")), (Ok(90), Ok(600), Ok(7200)));
        for wrong in ["", "0", "m", "-1", "1d", "99999999999999999h"] {
            assert!(seconds(wrong).is_err(), "{wrong}");
        }
    }
}
