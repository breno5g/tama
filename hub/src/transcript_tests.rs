use std::io::Write;

use serde_json::json;

use super::*;

fn user(content: Value) -> Value {
    json!({ "type": "user", "message": { "content": content } })
}

fn assistant(block: Value) -> Value {
    json!({ "type": "assistant", "message": { "content": [block] } })
}

fn said(text: &str) -> Vec<Entry> {
    vec![Entry::User { text: text.into(), at: None }]
}

#[test]
fn shows_what_the_user_wrote_and_hides_notices() {
    assert_eq!(entries_of(&user(json!("fix it"))), said("fix it"));
    assert_eq!(entries_of(&user(json!("why <command-name>x</command-name>?"))), said("why <command-name>x</command-name>?"));
    assert_eq!(entries_of(&user(json!("<bash-input>ls -a</bash-input>"))), said("!ls -a"));
    let command = "<command-message>m</command-message>\n<command-name>/model</command-name>\n<command-args>opus</command-args>";
    assert_eq!(entries_of(&user(json!(command))), said("/model opus"));
    assert_eq!(entries_of(&user(json!("[Request interrupted by user for tool use]"))), [Entry::Interrupted]);
    assert_eq!(entries_of(&user(json!("<task-notification>done</task-notification>"))), []);
    for flag in ["isMeta", "isSidechain", "isCompactSummary"] {
        let mut hidden = user(json!("hidden"));
        hidden[flag] = json!(true);
        assert!(is_hidden(&hidden, Thread::Main), "{flag}");
    }
    let queued = json!({ "type": "attachment", "attachment": { "type": "queued_command", "prompt": "also this" } });
    assert_eq!(entries_of(&queued), said("also this"));
}

#[test]
fn finds_what_has_pictures_in_the_whole_conversation() {
    let path = std::env::temp_dir().join(format!("tama-pictures-{}.jsonl", std::process::id()));
    let call = |id: &str, command: &str| assistant(json!({ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": command } }));
    let result = |id: &str| user(json!([{ "type": "tool_result", "tool_use_id": id, "content": "shown: {\"show\":\"/a.png\",\"text\":\"A\"}" }]));
    let first = user(json!("draw")).to_string() + "\n";
    let second = [user(json!("again")), assistant(json!({ "type": "text", "text": "![B](/b.png)" })), assistant(json!({ "type": "text", "text": "done" }))];
    let mut lines = first.clone();
    for record in [call("t1", "tama-hub show /a.png A"), result("t1"), call("t2", "cat log"), result("t2")] {
        lines += &format!("{record}\n");
    }
    let second_at = lines.len() as u64;
    lines += &second.map(|record| format!("{record}\n")).concat();
    std::fs::write(&path, lines).unwrap();
    let found = read_pictured(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let [shown, linked] = &found[..] else { panic!("not two: {found:?}") };
    assert!(matches!(&shown.entry, Entry::Result { id, .. } if id == "t1"));
    assert_eq!((shown.from, linked.from), (0, second_at));
    assert_eq!(linked.entry, Entry::Assistant { text: "![B](/b.png)".into() });
}

#[test]
fn tells_what_waits_in_the_queue_but_not_the_notices() {
    let change = |operation: &str, content: Value| entries_of(&json!({ "type": "queue-operation", "operation": operation, "content": content }));
    let queue = |operation: &str, text: Option<&str>| vec![Entry::Queue { operation: operation.into(), text: text.map(Into::into) }];
    assert_eq!(change("enqueue", json!("also this")), queue("enqueue", Some("also this")));
    assert_eq!(change("dequeue", Value::Null), queue("dequeue", None));
    assert_eq!(change("enqueue", json!("<task-notification>done</task-notification>")), []);
}

#[test]
fn shows_tools_with_their_results() {
    let call = assistant(json!({ "type": "tool_use", "id": "t1", "name": "Bash", "input": { "description": "List", "command": "ls" } }));
    assert_eq!(entries_of(&call), [Entry::Tool { id: "t1".into(), name: "Bash".into(), input: "ls".into(), can_show: false }]);
    let output = "é".repeat(TOOL_TEXT_CHARS + 1);
    let result = user(json!([{ "type": "tool_result", "tool_use_id": "t1", "is_error": true, "content": [{ "type": "text", "text": output }] }]));
    let [Entry::Result { id, text, is_error: true, diff: None, .. }] = &entries_of(&result)[..] else { panic!("not a failed result") };
    assert_eq!((id.as_str(), text.chars().count()), ("t1", TOOL_TEXT_CHARS + 1));
}

#[test]
fn continues_where_it_stopped_and_waits_for_whole_lines() {
    let path = std::env::temp_dir().join(format!("tama-transcript-{}.jsonl", std::process::id()));
    let mut file = File::create(&path).unwrap();
    for index in 0..OPENING_ENTRIES + 5 {
        writeln!(file, "{}", user(json!(format!("m{index}")))).unwrap();
    }
    let opening = read_chat(&path, Thread::Main, None).unwrap();
    assert!(opening.is_partial);
    assert_eq!(opening.entries.len(), OPENING_ENTRIES);

    let (start, end) = (r#"{"type":"user","mess"#, r#"age":{"content":"late"}}"#);
    write!(file, "{start}").unwrap();
    let waiting = read_chat(&path, Thread::Main, Some(opening.next)).unwrap();
    assert_eq!((waiting.entries.len(), waiting.next), (0, opening.next));
    writeln!(file, "{end}").unwrap();
    assert_eq!(read_chat(&path, Thread::Main, Some(waiting.next)).unwrap().entries, [Entry::User { text: "late".into(), at: Some(opening.next) }]);
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn shows_what_an_edit_changed() {
    let diff = |outcome: Value| {
        let mut record = user(json!([{ "type": "tool_result", "tool_use_id": "t1", "content": "ok" }]));
        record["toolUseResult"] = outcome;
        let Some(Entry::Result { diff, .. }) = entries_of(&record).pop() else { panic!("not a result") };
        diff
    };
    let edited = json!({ "structuredPatch": [{ "newStart": 5, "lines": [" a", "-b", "+c", "+d"] }] });
    assert_eq!(diff(edited), Some(Diff { added: 2, removed: 1, text: "@@ linha 5\n a\n-b\n+c\n+d".into() }));
    let created = json!({ "type": "create", "content": "x\ny", "structuredPatch": [] });
    assert_eq!(diff(created), Some(Diff { added: 2, removed: 0, text: "+x\n+y".into() }));
    assert_eq!(diff(json!("User rejected tool use")), None);
}

#[test]
fn follows_the_task_list_from_the_start_of_the_conversation() {
    let result = |outcome: Value| {
        json!({ "type": "user", "toolUseResult": outcome, "message": { "content": [{ "type": "tool_result", "tool_use_id": "t", "content": "" }] } })
    };
    let path = std::env::temp_dir().join(format!("tama-tasks-{}.jsonl", std::process::id()));
    let mut file = File::create(&path).unwrap();
    writeln!(file, "{}", result(json!({ "task": { "id": "1", "subject": "Fix" } }))).unwrap();
    for _ in 0..OPENING_ENTRIES {
        writeln!(file, "{}", user(json!("later"))).unwrap();
    }
    writeln!(file, "{}", result(json!({ "taskId": "1", "statusChange": { "from": "pending", "to": "completed" } }))).unwrap();
    let entries = read_chat(&path, Thread::Main, None).unwrap().entries;
    std::fs::remove_file(&path).unwrap();
    let task = |subject: Option<&str>, status: &str| Entry::Task { id: "1".into(), subject: subject.map(Into::into), status: status.into() };
    assert_eq!(entries.first(), Some(&task(Some("Fix"), "pending")));
    assert_eq!(entries.last(), Some(&task(None, "completed")));
}

#[test]
fn measures_the_context_by_the_last_answer() {
    let mut answer = assistant(json!({ "type": "text", "text": "hi" }));
    answer["message"]["usage"] = json!({ "input_tokens": 2, "cache_read_input_tokens": 90, "cache_creation_input_tokens": 5, "output_tokens": 3 });
    assert_eq!(context_used(&answer), Some(100));
    answer["isSidechain"] = json!(true);
    assert_eq!(context_used(&answer), None);
    assert_eq!(context_used(&assistant(json!({ "type": "text", "text": "API error" }))), None);
}

#[test]
fn finds_the_last_title_of_the_conversation() {
    let title = |text: &str| json!({ "type": "ai-title", "aiTitle": text, "sessionId": "s1" }).to_string();
    let tail = ["cut off\"}".into(), title("Old"), title("Fix the cart"), title(" "), json!({ "type": "mode" }).to_string()].join("\n");
    assert_eq!(latest_in(tail.as_bytes()), Latest { context_used: None, title: Some("Fix the cart".into()) });
}

#[test]
fn finds_images_again() {
    let image = |data: &str| json!({ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": data } });
    let path = std::env::temp_dir().join(format!("tama-images-{}.jsonl", std::process::id()));
    let mut file = File::create(&path).unwrap();
    writeln!(file, "{}", user(json!("before"))).unwrap();
    writeln!(file, "{}", user(json!([{ "type": "text", "text": "see" }, image("one"), image("two")]))).unwrap();
    let mut shot = user(json!([{ "type": "tool_result", "tool_use_id": "t1", "content": [image("three")] }]));
    shot["isSidechain"] = json!(true);
    writeln!(file, "{shot}").unwrap();

    let images = |thread: Thread| {
        let entries = read_chat(&path, thread, None).unwrap().entries;
        let read = |entry: &Entry| match entry {
            Entry::Image { at, index, tool_id } => Some((read_image(&path, *at, *index).unwrap().unwrap().data, tool_id.clone())),
            _ => None,
        };
        entries.iter().filter_map(read).collect::<Vec<_>>()
    };
    assert_eq!(images(Thread::Main), [("one".into(), None), ("two".into(), None)]);
    assert_eq!(images(Thread::Agent).last(), Some(&("three".into(), Some("t1".into()))));
    assert_eq!(read_image(&path, 0, 0).unwrap(), None);
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn drops_the_prompts_undone_with_rewind() {
    let path = std::env::temp_dir().join(format!("tama-rewind-{}.jsonl", std::process::id()));
    let record = |id: &str, parent: Option<&str>, kind: &str, text: &str| {
        let message = json!({ "content": [{ "type": "text", "text": text }] });
        json!({ "type": kind, "uuid": id, "parentUuid": parent, "message": message }).to_string() + "\n"
    };
    let start = [record("1", None, "user", "one"), record("2", Some("1"), "assistant", "did one"), record("3", Some("2"), "user", "two"), record("4", Some("3"), "assistant", "did two")].concat();
    let again = record("5", Some("2"), "user", "two, better");
    let after = record("6", Some("5"), "user", "three") + &record("7", Some("gone"), "user", "after compacting");
    let two_at = (start.find("\"two\"").unwrap() - start[..start.find("\"two\"").unwrap()].rfind('\n').unwrap()) as u64;
    let two_at = start.find("\"two\"").unwrap() as u64 - two_at + 1;
    std::fs::write(&path, format!("{start}{again}{after}")).unwrap();

    let texts = |chat: &Chat| -> Vec<String> {
        chat.entries.iter().map(|entry| match entry {
            Entry::User { text, .. } | Entry::Assistant { text } => text.clone(),
            other => format!("{other:?}"),
        }).collect()
    };
    let whole = read_chat(&path, Thread::Main, None).unwrap();
    assert_eq!(texts(&whole), ["one", "did one", "two, better", "three", "after compacting"]);
    let news = read_chat(&path, Thread::Main, Some(start.len() as u64)).unwrap();
    assert_eq!(news.entries[0], Entry::Rewound { to: two_at });
    assert_eq!(texts(&news)[1..], ["two, better", "three", "after compacting"]);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn shows_what_a_command_of_claude_code_answers() {
    let record = |content: &str| json!({ "type": "system", "subtype": "local_command", "content": content });
    let output = |text: &str| vec![Entry::Output { text: text.into() }];
    assert_eq!(entries_of(&record("<local-command-stdout>\u{1b}[1mContext\u{1b}[22m 20%\n  tools</local-command-stdout>")), output("Context 20%\n  tools"));
    assert_eq!(entries_of(&user(json!("<local-command-stdout>Goal set</local-command-stdout>"))), output("Goal set"));
    assert_eq!(entries_of(&record("<local-command-stdout></local-command-stdout>")), vec![]);
    let command = "<command-name>/rename</command-name>\n<command-args>Teste</command-args>";
    assert_eq!(entries_of(&record(command)), vec![Entry::User { text: "/rename Teste".into(), at: None }]);
}

#[test]
fn finds_what_was_shown_even_after_a_long_output() {
    let shown = Shown { show: "/a/b.png".into(), text: "Tela \"nova\"".into() };
    let text = format!("{}\n{}\nshown: not it", "x".repeat(9_000), shown.line());
    let entries = entries_of(&user(json!([{ "type": "tool_result", "tool_use_id": "t1", "content": text }])));
    let [Entry::Result { shown: found, .. }] = &entries[..] else { panic!("not a result") };
    assert_eq!(found, &[shown]);
}
