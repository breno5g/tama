use serde_json::json;

use super::*;
use crate::decision::PlanMode;

fn event(name: &str, extra: Value) -> Event {
    let mut body = json!({ "session_id": "s1", "cwd": "/work/tama", "transcript_path": "/t.jsonl", "hook_event_name": name });
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    serde_json::from_value(body).unwrap()
}

fn bash(command: &str) -> Value {
    json!({ "tool_name": "Bash", "tool_input": { "command": command } })
}

fn question() -> Value {
    json!({ "tool_name": "AskUserQuestion", "tool_input": { "questions": [{ "question": "Which DB?" }] } })
}

fn by_agent(mut extra: Value) -> Value {
    extra["agent_id"] = json!("sub");
    extra
}

fn waiting_on(call: Value) -> (State, oneshot::Receiver<Value>) {
    let mut state = State::default();
    let decision = state.apply(event("PermissionRequest", call), None, false, "r1".into(), 10).unwrap();
    (state, decision)
}

fn send(state: &mut State, name: &str, extra: Value) {
    assert!(state.apply(event(name, extra), None, false, "unused".into(), 20).is_none());
}

fn status(state: &State) -> Status {
    state.snapshot().sessions[0].status
}

fn answers(pairs: Value) -> Decision {
    Decision::Answer { answers: pairs.as_object().unwrap().clone() }
}

#[test]
fn follows_a_turn_from_prompt_to_final_message() {
    let mut state = State::default();
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "fix it" }));
    assert_eq!(status(&state), Status::Working);
    send(&mut state, "Stop", json!({ "last_assistant_message": "fixed" }));
    assert_eq!(status(&state), Status::Done);
    assert_eq!(state.snapshot().sessions[0].last_message, Some("fixed"));
    send(&mut state, "StopFailure", json!({ "last_assistant_message": "rate limit" }));
    assert_eq!(status(&state), Status::Failed);
    send(&mut state, "SessionEnd", json!({}));
    assert!(state.snapshot().sessions.is_empty());
}

#[test]
fn delivers_allow_and_deny_in_the_shape_claude_code_expects() {
    let (mut state, mut decision) = waiting_on(bash("ls"));
    assert_eq!(status(&state), Status::Waiting);
    state.answer("r1", Decision::Allow { mode: None }).unwrap();
    let output = decision.try_recv().unwrap();
    assert_eq!(output["hookSpecificOutput"]["hookEventName"], "PermissionRequest");
    assert_eq!(output["hookSpecificOutput"]["decision"], json!({ "behavior": "allow" }));
    assert_eq!(status(&state), Status::Working);
    assert_eq!(state.answer("r1", Decision::Allow { mode: None }), Err(AnswerError::Gone));

    let (mut state, mut decision) = waiting_on(bash("rm x"));
    state.answer("r1", Decision::Deny { message: Some("no".into()) }).unwrap();
    assert_eq!(
        decision.try_recv().unwrap()["hookSpecificOutput"]["decision"],
        json!({ "behavior": "deny", "message": "no" })
    );
}

#[test]
fn answers_a_question_only_when_complete() {
    let (mut state, mut decision) = waiting_on(question());
    for incomplete in [Decision::Allow { mode: None }, answers(json!({})), answers(json!({ "Which DB?": " " }))] {
        assert!(matches!(state.answer("r1", incomplete), Err(AnswerError::Invalid(_))));
    }
    state.answer("r1", answers(json!({ "Which DB?": "the usual" }))).unwrap();
    assert_eq!(
        decision.try_recv().unwrap()["hookSpecificOutput"]["decision"]["updatedInput"],
        json!({ "questions": [{ "question": "Which DB?" }], "answers": { "Which DB?": "the usual" } })
    );
}

#[test]
fn rejects_answers_for_a_plain_permission() {
    let (mut state, _decision) = waiting_on(bash("ls"));
    assert!(matches!(state.answer("r1", answers(json!({}))), Err(AnswerError::Invalid(_))));
    assert_eq!(status(&state), Status::Waiting);
}

#[test]
fn withdraws_a_request_answered_in_the_terminal() {
    let answered = json!({ "tool_name": "AskUserQuestion",
        "tool_input": { "questions": [{ "question": "Which DB?" }], "answers": { "Which DB?": "pg" } } });
    for (call, name, extra) in [
        (bash("ls"), "PostToolUse", bash("ls")),
        (bash("ls"), "PostToolUseFailure", bash("ls")),
        (question(), "PostToolUse", answered),
        (bash("ls"), "Interrupt", json!({})),
        (bash("ls"), "Stop", json!({})),
        (bash("ls"), "SessionEnd", json!({})),
    ] {
        let (mut state, mut decision) = waiting_on(call);
        send(&mut state, name, extra);
        assert!(state.snapshot().requests.is_empty(), "{name}");
        assert_eq!(decision.try_recv(), Err(oneshot::error::TryRecvError::Closed), "{name}");
    }
}

#[test]
fn keeps_a_request_when_something_else_moves() {
    let (mut state, _decision) = waiting_on(bash("ls"));
    send(&mut state, "PostToolUse", bash("pwd"));
    send(&mut state, "SubagentStop", by_agent(json!({})));
    assert_eq!(status(&state), Status::Waiting);

    let (mut state, _decision) = waiting_on(by_agent(bash("ls")));
    send(&mut state, "Stop", json!({}));
    assert_eq!(state.snapshot().requests.len(), 1);
    send(&mut state, "SubagentStop", by_agent(json!({})));
    assert_eq!(status(&state), Status::Done);
}

#[test]
fn background_subagent_does_not_reopen_a_finished_session() {
    let mut state = State::default();
    send(&mut state, "Stop", json!({}));
    send(&mut state, "PostToolUse", by_agent(bash("ls")));
    assert_eq!(status(&state), Status::Done);
}

#[test]
fn drops_sessions_that_vanished_without_ending() {
    let (mut state, _decision) = waiting_on(bash("ls"));
    let other = Event { session_id: "s2".into(), ..event("Stop", json!({})) };
    state.apply(other, None, false, "unused".into(), 10 + SESSION_TTL_SECS);
    let snapshot = state.snapshot();
    assert_eq!(snapshot.sessions.len(), 1);
    assert_eq!(snapshot.sessions[0].id, "s2");
    assert!(snapshot.requests.is_empty());
}

#[test]
fn ignores_events_it_does_not_know() {
    let mut state = State::default();
    send(&mut state, "SomethingNew", json!({ "x": 1 }));
    assert_eq!(status(&state), Status::Working);
}

#[test]
fn approves_a_plan_with_the_chosen_mode() {
    let plan = json!({ "tool_name": "ExitPlanMode", "tool_input": { "plan": "1. Do it" } });
    for (mode, expected) in [(None, "default"), (Some(PlanMode::AcceptEdits), "acceptEdits")] {
        let (mut state, mut decision) = waiting_on(plan.clone());
        state.answer("r1", Decision::Allow { mode }).unwrap();
        let output = decision.try_recv().unwrap();
        let decision = &output["hookSpecificOutput"]["decision"];
        assert_eq!(decision["updatedInput"], plan["tool_input"]);
        assert_eq!(decision["updatedPermissions"][0]["mode"], expected);
    }
    let (mut state, _decision) = waiting_on(bash("ls"));
    let refused = state.answer("r1", Decision::Allow { mode: Some(PlanMode::AcceptEdits) });
    assert!(matches!(refused, Err(AnswerError::Invalid(_))), "a mode is not for a command");
}

#[test]
fn notices_change_only_when_there_is_something_to_tell() {
    let mut state = State::default();
    let notices = |state: &State| serde_json::to_value(state.notices(0)).unwrap();
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "fix it" }));
    let quiet = notices(&state);
    assert_eq!(quiet, json!({ "requests": [], "finished": [], "working": [], "alerts": [], "jobs": [] }));
    send(&mut state, "PostToolUse", bash("ls"));
    assert_eq!(notices(&state), quiet, "a tool ran");

    send(&mut state, "Stop", json!({ "last_assistant_message": "fixed" }));
    let finished = notices(&state);
    assert_eq!(finished["finished"][0]["finished_at"], 20);
    state.apply(event("SubagentStop", by_agent(json!({}))), None, false, "unused".into(), 30);
    assert_eq!(notices(&state), finished, "a background subagent ended");

    let _decision = state.apply(event("PermissionRequest", bash("ls")), None, false, "r1".into(), 40);
    assert_eq!(notices(&state)["requests"][0]["cwd"], "/work/tama");
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "again" }));
    assert_eq!(notices(&state), quiet);
}

#[test]
fn stays_quiet_about_what_the_user_saw_or_muted() {
    let is_told = |state: &State| !state.notices(0).finished.is_empty();
    let mut state = State::default();
    state.apply(event("Stop", json!({})), None, true, "unused".into(), 10);
    assert!(!is_told(&state), "the user was at the computer");
    assert_eq!(status(&state), Status::Done);

    send(&mut state, "Stop", json!({}));
    assert!(is_told(&state));
    assert!(state.mute("s1", true));
    assert!(!is_told(&state));
    let _decision = state.apply(event("PermissionRequest", bash("ls")), None, false, "r1".into(), 40);
    assert_eq!(state.notices(0).requests.len(), 1, "a muted session still asks");
    assert!(!state.mute("other", true));
}

#[test]
fn follows_the_turn_of_a_session_in_tmux() {
    let mut state = State::default();
    let terminal = Terminal::fake();
    let prompt = event("UserPromptSubmit", json!({ "prompt": "fix it" }));
    state.apply(prompt, Some(terminal), false, "unused".into(), 10);
    assert_eq!(state.notices(0).working[0].started_at, 10);
    let _decision = state.apply(event("PermissionRequest", bash("ls")), None, false, "r1".into(), 11);
    assert!(state.notices(0).working.is_empty(), "it waits for the user");
    send(&mut state, "PostToolUse", bash("ls"));
    assert_eq!(state.notices(0).working[0].started_at, 10);
    send(&mut state, "Interrupt", json!({}));
    assert!(state.notices(0).working.is_empty());
    state.drop_dead_sessions();
    assert!(state.snapshot().sessions.is_empty(), "its process does not exist");
}

#[test]
fn joins_the_message_being_written() {
    let mut state = State::default();
    let batch = |id: &str, index: u32, delta: &str| json!({ "message_id": id, "index": index, "final": false, "delta": delta });
    send(&mut state, "MessageDisplay", batch("m1", 0, "one\n"));
    send(&mut state, "MessageDisplay", batch("m1", 2, "three\n"));
    assert_eq!(state.writing("s1").as_deref(), Some("one\n"), "the second batch is late");
    send(&mut state, "MessageDisplay", batch("m1", 1, "two\n"));
    assert_eq!(state.writing("s1").as_deref(), Some("one\ntwo\nthree\n"));
    send(&mut state, "MessageDisplay", by_agent(batch("m9", 0, "subagent\n")));
    send(&mut state, "MessageDisplay", batch("m2", 0, "next\n"));
    assert_eq!(state.writing("s1").as_deref(), Some("next\n"));
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "again" }));
    assert_eq!(state.writing("s1"), None);
}

#[test]
fn a_notice_starts_a_turn_but_is_not_what_was_asked() {
    let mut state = State::default();
    let notice = json!({ "prompt": "<task-notification>\n<task-id>b1</task-id>\n</task-notification>" });
    send(&mut state, "UserPromptSubmit", notice.clone());
    assert_eq!(state.sessions["s1"].last_prompt, None);
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "fix it" }));
    send(&mut state, "Stop", json!({ "last_assistant_message": "ok" }));
    send(&mut state, "UserPromptSubmit", notice);
    let session = &state.sessions["s1"];
    assert_eq!((session.last_prompt.as_deref(), session.status), (Some("fix it"), Status::Working));
}

#[test]
fn keeps_the_suggestion_until_the_next_prompt() {
    let suggestion = |state: &State| state.snapshot().sessions[0].suggestion.map(str::to_string);
    let mut state = State::default();
    send(&mut state, "Stop", json!({}));
    state.suggest("s1", "run the tests".into());
    assert_eq!(suggestion(&state).as_deref(), Some("run the tests"));
    assert_eq!(state.notices(0).finished[0].suggestion, Some("run the tests"));
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "no" }));
    state.suggest("s1", "read too late".into());
    assert_eq!(suggestion(&state), None);
}

#[test]
fn tells_the_model_and_how_much_context_is_taken() {
    let mut state = State::default();
    let measured = |model: &str| json!({ "model": model, "context_window": { "context_window_size": 200_000 } });
    send(&mut state, "PostToolBatch", measured("claude-opus-5-6"));
    send(&mut state, "PostToolBatch", by_agent(measured("claude-haiku-5-5")));
    state.use_latest("s1", Latest { context_used: Some(50_000), title: Some("Fix the cart".into()) });
    state.use_latest("s1", Latest::default());
    let snapshot = state.snapshot();
    assert_eq!(snapshot.sessions[0].title, Some("Fix the cart"));
    assert_eq!((snapshot.sessions[0].model, snapshot.sessions[0].context_percent), (Some("claude-opus-5-6"), Some(25)));
}

#[test]
fn a_script_asks_like_claude_does_even_when_quiet() {
    let mut state = State::new(true);
    let question = Question { text: "Deploy?".into(), options: vec!["yes".into(), "no".into()], origin: Some("ci".into()), caller: Default::default() };
    let mut answer = state.ask(&question, None, "q1".into(), 1);
    state.scripts.update_job(Default::default(), 1);
    state.drop_dead_sessions();
    let notices = state.notices(0);
    assert_eq!((notices.requests.len(), notices.requests[0].cwd, notices.jobs.len()), (1, "ci", 0));

    let answers = json!({ "Deploy?": "yes" }).as_object().unwrap().clone();
    state.answer("q1", Decision::Answer { answers }).unwrap();
    let output = answer.try_recv().unwrap();
    assert_eq!(output["hookSpecificOutput"]["decision"]["updatedInput"]["answers"]["Deploy?"], "yes");
    let alert = |text: &str| serde_json::from_value(json!({ "text": text })).unwrap();
    state.scripts.alert("a1".into(), alert("while quiet"), 5);
    state.set_quiet(false, 6);
    state.scripts.alert("a2".into(), alert("later"), 7);
    assert_eq!((state.notices(0).jobs.len(), state.notices(0).alerts.len(), state.snapshot().alerts.len()), (1, 1, 2));
    assert!(state.notices(8).alerts.is_empty(), "this device had them off until 8");
}

#[test]
fn a_script_asks_in_its_conversation_until_it_ends() {
    let mut state = State::default();
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "go" }));
    let question = Question { text: "Deploy?".into(), options: vec![], origin: None, caller: Default::default() };
    let _answer = state.ask(&question, Some("s1".into()), "q1".into(), 1);
    send(&mut state, "PostToolBatch", json!({}));
    assert_eq!(state.snapshot().requests[0].session_id, "s1");
    assert!(state.is_waiting("s1"));
    assert!(state.withdraw("q1") && !state.is_waiting("s1"));
}

#[test]
fn an_archived_session_comes_back_with_something_new() {
    let mut state = State::default();
    send(&mut state, "Stop", json!({}));
    assert!(state.archive("s1", true));
    assert!(state.snapshot().sessions[0].is_archived && state.notices(0).finished.is_empty());
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "again" }));
    assert!(!state.snapshot().sessions[0].is_archived);
    assert!(!state.archive("other", true));
}

fn send_as(state: &mut State, id: &str, name: &str, extra: Value) {
    let mut event = event(name, extra);
    event.session_id = id.into();
    state.apply(event, Some(Terminal::fake()), false, "unused".into(), 20);
}

#[test]
fn after_clear_the_next_session_takes_the_place_of_the_old_one() {
    let mut state = State::default();
    send_as(&mut state, "s1", "UserPromptSubmit", json!({ "prompt": "go" }));
    send_as(&mut state, "s1", "SessionEnd", json!({ "reason": "clear" }));
    let snapshot = state.snapshot();
    let cleared = &snapshot.sessions[0];
    assert_eq!((cleared.id, cleared.is_cleared, cleared.last_prompt, cleared.has_terminal), ("s1", true, None, true));
    state.mute("s1", true);
    state.use_latest("s1", Latest { context_used: Some(1), title: Some("Old".into()) });
    assert_eq!(state.snapshot().sessions[0].title, None);

    send_as(&mut state, "s2", "UserPromptSubmit", json!({ "prompt": "again" }));
    let next = state.snapshot();
    assert_eq!(next.sessions.len(), 1);
    assert_eq!((next.sessions[0].id, next.sessions[0].follows, next.sessions[0].is_muted), ("s2", Some("s1"), true));
    send_as(&mut state, "s2", "SessionEnd", json!({ "reason": "logout" }));
    assert!(state.snapshot().sessions.is_empty());
}

#[test]
fn a_resumed_session_comes_back_to_the_list_before_its_next_prompt() {
    let mut state = State::default();
    send(&mut state, "UserPromptSubmit", json!({ "prompt": "go" }));
    send(&mut state, "SessionEnd", json!({ "reason": "other" }));
    for source in ["startup", "clear", "compact"] {
        send(&mut state, "SessionStart", json!({ "source": source }));
        assert!(state.snapshot().sessions.is_empty(), "{source}");
    }
    send(&mut state, "SessionStart", json!({ "source": "resume" }));
    assert_eq!((state.snapshot().sessions[0].id, status(&state)), ("s1", Status::Done));

    send(&mut state, "UserPromptSubmit", json!({ "prompt": "again" }));
    send(&mut state, "SessionStart", json!({ "source": "compact" }));
    assert_eq!(status(&state), Status::Working);
}
