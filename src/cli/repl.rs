// Interactive line-by-line linting.
//
// The batch lint path answers after a whole file or stdin stream ends, which
// is the wrong shape for checking one sentence at a time while writing. This
// loop keeps one scanner alive, lints each line as it arrives, and answers
// before reading the next, so the ruleset load is paid once per session
// rather than once per sentence.

use anyhow::Result;
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

use zhtw_mcp::engine::scan::{ContentType, Scanner};
use zhtw_mcp::rules::ruleset::Profile;

/// Everything the loop needs that the command line and the project config
/// resolved before it started.
pub(crate) struct ReplParams<'a> {
    pub(crate) profile: Profile,
    pub(crate) overrides_path: &'a Path,
    pub(crate) packs_dir: &'a Path,
    pub(crate) active_packs: &'a [String],
}

/// Build the scanner the same way convert does, from the embedded ruleset
/// merged with overrides and the active packs, then run the loop on stdio.
///
/// Plain text rather than Markdown: a typed line is prose, and Markdown
/// exclusion would silently skip a line that happens to start with four
/// spaces or sit inside what the parser reads as a code span.
pub(crate) fn run_repl(params: &ReplParams<'_>) -> Result<()> {
    let ruleset = zhtw_mcp::rules::loader::load_embedded_ruleset()?;
    let store = zhtw_mcp::rules::store::OverrideStore::open(params.overrides_path)?;
    let pack_store = zhtw_mcp::rules::store::PackStore::new(params.packs_dir.to_path_buf());
    let (spelling_rules, case_rules) = zhtw_mcp::rules::store::build_merged_rules(
        &ruleset.spelling_rules,
        &ruleset.case_rules,
        &store,
        &pack_store,
        params.active_packs,
    );
    let scanner = Scanner::new(spelling_rules, case_rules);

    let stdin = std::io::stdin();
    let interactive = stdin.is_terminal();
    let mut input = stdin.lock();
    let mut output = std::io::stdout().lock();
    run_loop(
        &mut input,
        &mut output,
        &scanner,
        params.profile,
        interactive,
    )
}

/// Read lines until EOF or a quit command, answering each one.
///
/// The prompt and the banner go to stderr and only on a terminal, so piping
/// lines in gives one clean answer block per line on stdout and nothing
/// else. A broken pipe on stdout ends the session quietly: the reader went
/// away, which is a normal way for a pipeline to finish, not a failure.
fn run_loop(
    input: &mut impl BufRead,
    output: &mut impl Write,
    scanner: &Scanner,
    profile: Profile,
    interactive: bool,
) -> Result<()> {
    if interactive {
        eprintln!("zhtw-mcp repl: type a line to lint it, :help for commands, :quit to leave");
    }
    let mut line = String::new();
    loop {
        if interactive {
            eprint!("> ");
            std::io::stderr().flush()?;
        }
        line.clear();
        if input.read_line(&mut line)? == 0 {
            return Ok(());
        }
        // Windows line endings arrive as a trailing carriage return that is
        // not part of the sentence the user typed.
        let text = line.trim_end_matches(['\n', '\r']);
        match text.trim() {
            "" => continue,
            ":quit" | ":exit" => return Ok(()),
            ":help" => {
                if !write_line(output, ":quit  leave (Ctrl-D also works)")? {
                    return Ok(());
                }
                if !write_line(output, ":help  show this list")? {
                    return Ok(());
                }
                continue;
            }
            _ => {}
        }
        let issues = scanner
            .scan_for_content_type(text, ContentType::Plain, profile)
            .issues;
        if issues.is_empty() {
            if !write_line(output, "ok")? {
                return Ok(());
            }
            continue;
        }
        for issue in &issues {
            let answer = if issue.suggestions.is_empty() {
                format!("{} ({})", issue.found, issue.severity.name())
            } else {
                format!("{} -> {}", issue.found, issue.suggestions.join(" / "))
            };
            if !write_line(output, &answer)? {
                return Ok(());
            }
        }
    }
}

/// Write one answer line and flush, so an interactive user sees the answer
/// before the next prompt. Returns false when the reader closed the pipe.
fn write_line(output: &mut impl Write, text: &str) -> Result<bool> {
    match writeln!(output, "{text}").and_then(|()| output.flush()) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        Err(e) => Err(e.into()),
    }
}
