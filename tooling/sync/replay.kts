// Standalone protocol probe. This reads the same wire examples as the web test.
import java.io.File
import java.util.UUID
import org.json.JSONObject

fun JSONObject.rows(key: String) = getJSONArray(key).let { array ->
    List(array.length()) { array.getJSONObject(it) }
}

val trace = JSONObject(File("packages/domain/fixtures/sync.json").readText())
val snapshots = trace.rows("snapshots")
val titles = mutableListOf<String>()
val answers = mutableListOf<String>()
var cursor: Long? = null
var loads = 0
for (stream in trace.rows("streams")) {
    if (cursor == null) {
        val snapshot = snapshots[loads++]
        cursor = snapshot.getLong("seq")
        titles += snapshot.rows("albums").map { it.getString("title") }
    }
    var next = stream.getLong("after")
    check(cursor == next)
    val pending = mutableListOf<String>()
    for (row in stream.rows("changes")) {
        val seq = row.getLong("seq")
        if (seq <= next) continue
        if (seq != next + 1) break
        next = seq
        if (row.getString("entity") == "album") {
            pending += row.getJSONObject("data").getString("title")
        }
    }
    val end = stream.getString("end")
    if (end == "gap") check(next < stream.rows("changes").last().getLong("seq"))
    if (end == "live") check(stream.getJSONObject("payload").getLong("seq") == next)
    if (end == "reset") {
        check(stream.getJSONObject("payload").getString("reason") == "cursor_expired")
        cursor = null
    } else {
        cursor = next
        titles += pending
    }
}
for (write in trace.rows("writes")) {
    val id = UUID.fromString(write.getJSONObject("mutation").getString("mutationId"))
    var pending: UUID? = id
    for (reply in write.rows("responses")) {
        check(pending == id)
        if (reply.getInt("status") == 0) {
            answers += "unconfirmed"
            continue
        }
        val body = reply.getJSONObject("body")
        when (reply.getInt("status")) {
            200 -> {
                check(UUID.fromString(body.getString("mutationId")) == id)
                val result = body.getJSONObject("outcome")
                check(result.getString("status") == "conflict")
                val field = result.rows("conflicts").first()
                answers += listOf("conflict", field.getString("current"), field.getString("attempted")).joinToString(":")
            }
            422 -> {
                val code = body.getString("code").takeIf { it == "validation_failed" } ?: "internal_error"
                answers += "failed:" + code + ":" + body.getString("detail")
            }
            else -> error("Unexpected answer")
        }
        pending = null
    }
    check(pending == null)
}
val expected = trace.getJSONObject("expected")
check(loads == snapshots.size && cursor == expected.getLong("seq"))
check(titles == expected.getJSONArray("titles").toList())
check(answers == expected.getJSONArray("answers").toList())
println("Kotlin sync trace passed")
