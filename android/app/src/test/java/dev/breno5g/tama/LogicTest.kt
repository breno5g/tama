package dev.breno5g.tama

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.assertFalse
import org.junit.Test

class LogicTest {
    private val token = "a1".repeat(32)

    @Test
    fun pairsOnlyWithTailscaleAddresses() {
        assertEquals(Pairing("100.79.1.2:8263", token), Pairing.parse("tama://100.79.1.2:8263/$token"))
        assertEquals(Pairing("100.79.1.2:8263", token), Pairing.parse("http://100.79.1.2:8263/#$token"))
        listOf(
            "tama://100.63.1.2:8263/$token",
            "tama://100.128.1.2:8263/$token",
            "tama://192.168.1.2:8263/$token",
            "tama://100.79.1.2:8263@evil.example/$token",
            "tama://100.79.1.2.evil.example:8263/$token",
            "tama://100.79.1.2:8263/short",
            "http://100.79.1.2:8263/$token",
            "http://192.168.1.2:8263/#$token",
            "http://100.79.1.2:8263/#short",
            "https://example.com",
            "",
        ).forEach { assertNull(it, Pairing.parse(it)) }
    }

    @Test
    fun readsWhatTheHubSends() {
        val notices = Notices.parse(
            """{"requests":[{"id":"r1","session_id":"s1","cwd":"/work/tama","title":"Fix the cart","tool_name":"Bash","tool_input":{"command":"ls"},"created_at":1}],
                "finished":[{"session_id":"s2","cwd":"/","status":"failed","last_message":null,"has_terminal":true,"finished_at":7,"suggestion":"run it"}],
                "working":[{"session_id":"s3","cwd":"/work/app/android","project":"app","prompt":null,"started_at":9}],
                "alerts":[{"id":"a1","text":"done","title":null,"origin":"ci","is_error":true,"is_silent":false,"at":3,"url":"javascript:x","image":"/tmp/a.png"}],
                "jobs":[{"id":"j1","title":"Build","text":null,"percent":40,"started_at":5}]}""",
        )
        assertEquals(listOf(Request("r1", "s1", "tama", "Bash", Ask.Permission("ls"), title = "Fix the cart")), notices.requests)
        assertEquals(listOf(Finished("s2", "/", hasFailed = true, message = "", canReply = true, finishedAt = 7, suggestion = "run it")), notices.finished)
        assertEquals(listOf(Working("s3", "app", prompt = "", startedAt = 9)), notices.working)
        assertEquals(listOf(Alert("a1", null, "ci", "done", isError = true, isSilent = false, url = null, image = "/tmp/a.png")), notices.alerts)
        assertEquals(listOf(Job("j1", "Build", text = "", percent = 40, startedAt = 5)), notices.jobs)
    }

    @Test
    fun readsAtAGlance() {
        assertEquals("Feito\n- o total usa * 2 em a_b", plainText("## Feito\n- o **total** usa * 2 em `a_b`\n"))
        assertEquals("conserta o carrinho", glance(" conserta\n\n o carrinho "))
        assertEquals("a".repeat(70) + "…", glance("a".repeat(71)))
    }

    @Test
    fun neverOffersToAllowACommandThatIsCut() {
        fun bash(command: String) = Ask.parse("Bash", JSONObject().put("command", command), "/work")
        assertEquals(Ask.OpenToRead, bash("echo ".repeat(60) + "; rm -rf ~"))
        assertEquals(Ask.OpenToRead, bash("true\n".repeat(6) + "rm -rf ~"))
    }

    @Test
    fun tellsInWordsWhatIsAskedWithoutLeavingAnythingOut() {
        fun ask(tool: String, input: String) = Ask.parse(tool, JSONObject(input), "/work/app")
        assertEquals(
            Ask.Permission("src/a.js\n− one\n+ two\n+ three"),
            ask("Edit", """{"file_path":"/work/app/src/a.js","old_string":"one","new_string":"two\nthree","replace_all":false}"""),
        )
        assertEquals(Ask.Permission("/etc/hosts\n+ x"), ask("Write", """{"file_path":"/etc/hosts","content":"x"}"""))
        assertEquals(Ask.Permission("ls\nrun_in_background: true"), ask("Bash", """{"command":"ls","description":"List","run_in_background":true}"""))
        assertEquals(Ask.Permission("query: x"), ask("mcp__jira__search", """{"query":"x"}"""))
        assertEquals(Ask.Permission("file_path: 1"), ask("Edit", """{"file_path":1}"""))
    }

    @Test
    fun answersOnlyASingleQuestion() {
        val question = JSONObject().put("question", "Cor?").put("options", JSONArray().put(JSONObject().put("label", "Azul")))
        fun ask(vararg questions: JSONObject) = Ask.parse("AskUserQuestion", JSONObject().put("questions", JSONArray(questions)), "/work")
        assertEquals(Ask.Question("Cor?", listOf("Azul")), ask(question))
        assertEquals(Ask.OpenToRead, ask(question, question))
    }

    @Test
    fun sumsOnlyToday() {
        val days = org.json.JSONArray("""[{"days_ago":0,"cost":1.5,"is_priced":true},{"days_ago":0,"cost":0,"is_priced":false},{"days_ago":1,"cost":9,"is_priced":true}]""")
        assertEquals(1.5 to false, costOfToday(days))
        val now = java.time.ZonedDateTime.parse("2026-12-24T10:00:00-03:00")
        assertEquals("15:30", moment(now.withHour(15).withMinute(30).toEpochSecond(), now))
        assertTrue(moment(now.plusDays(2).toEpochSecond(), now).endsWith("10:00"))
    }

    @Test
    fun shortcutsAreNotLinks() {
        assertEquals("/dictate", shortcutPlace("tama://shortcut/dictate"))
        assertNull(shortcutPlace("tama://shortcut/other"))
        assertNull(linkedPlace("tama://shortcut/dictate"))
        assertNull(linkedPlace("tama://open/dictate"))
    }

    @Test
    fun opensLinksOnlyToPlaces() {
        assertEquals("/t/my%20work/2", linkedPlace("tama://open/t/my%20work/2"))
        assertEquals("/p/7", linkedPlace("tama://open/p/7"))
        listOf("tama://open/x/1", "tama://open/s/a/../b", "tama://open", "tama://open/p/7#x").forEach { assertNull(it, linkedPlace(it)) }
    }

    @Test
    fun opensWhatWasChosen() {
        assertEquals("/s/s1", placeOf(Choices.Tap.CHAT, "s1", "r1"))
        assertEquals("/n/r1", placeOf(Choices.Tap.ITEM, "s1", "r1"))
        assertEquals("/n/a1", placeOf(Choices.Tap.CHAT, null, "a1"))
        assertNull(placeOf(Choices.Tap.ITEM, null, null))
        assertEquals(Choices.InApp.QUIET, choiceOf<Choices.InApp>("quiet"))
        assertNull(choiceOf<Choices.InApp>("other"))
    }

    @Test
    fun asksToUnlockAfterAWhileAway() {
        assertTrue(AppLock.mustAsk(isUnlocked = false, leftAt = null, now = 0))
        assertFalse(AppLock.mustAsk(isUnlocked = true, leftAt = null, now = 9_999_999))
        assertFalse(AppLock.mustAsk(isUnlocked = true, leftAt = 1_000, now = 1_000 + AppLock.GRACE_MS))
        assertTrue(AppLock.mustAsk(isUnlocked = true, leftAt = 1_000, now = 1_001 + AppLock.GRACE_MS))
    }

    @Test
    fun `cuts a long text where it sounds natural`() {
        assertEquals(listOf("oi"), speechParts(" oi ", 10))
        assertEquals(listOf("uma frase.", "outra frase"), speechParts("uma frase. outra frase", 15))
        assertEquals(listOf("aaaa", "aaaa", "a"), speechParts("aaaaaaaaa", 4))
        assertEquals(emptyList<String>(), speechParts("  ", 4))
    }
}
