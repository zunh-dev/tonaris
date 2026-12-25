// Standalone protocol probe. This reads the same wire examples as the web test.
import Foundation

struct Trace: Decodable {
    struct Album: Decodable { let title: String }
    struct Snapshot: Decodable { let seq: Int64; let albums: [Album] }
    struct Change: Decodable {
        let seq: Int64
        let entity: String
        let data: Album?

        enum Keys: CodingKey { case seq, entity, data }
        init(from decoder: Decoder) throws {
            let fields = try decoder.container(keyedBy: Keys.self)
            seq = try fields.decode(Int64.self, forKey: .seq)
            entity = try fields.decode(String.self, forKey: .entity)
            data = entity == "album" ? try fields.decode(Album.self, forKey: .data) : nil
        }
    }
    struct Payload: Decodable { let reason: String?; let seq: Int64? }
    struct Stream: Decodable {
        let after: Int64
        let changes: [Change]
        let end: String
        let payload: Payload?
    }
    struct Mutation: Decodable { let mutationId: UUID }
    struct Conflict: Decodable { let current, attempted: String }
    struct Outcome: Decodable { let status: String; let conflicts: [Conflict] }
    struct Body: Decodable {
        let mutationId: UUID?
        let outcome: Outcome?
        let detail, code: String?
    }
    struct Reply: Decodable { let status: Int; let body: Body? }
    struct Write: Decodable { let mutation: Mutation; let responses: [Reply] }
    struct Expected: Decodable { let titles, answers: [String]; let seq: Int64 }

    let snapshots: [Snapshot]
    let streams: [Stream]
    let writes: [Write]
    let expected: Expected
}

let file = URL(fileURLWithPath: "packages/domain/fixtures/sync.json")
let trace = try JSONDecoder().decode(Trace.self, from: Data(contentsOf: file))
var titles = [String]()
var answers = [String]()
var cursor: Int64?
var loads = 0
for stream in trace.streams {
    if cursor == nil {
        let snapshot = trace.snapshots[loads]
        loads += 1
        cursor = snapshot.seq
        titles += snapshot.albums.map { $0.title }
    }
    precondition(cursor == stream.after)
    var next = stream.after
    var pending = [String]()
    for row in stream.changes where row.seq > next {
        guard row.seq == next + 1 else { break }
        next = row.seq
        if let album = row.data { pending.append(album.title) }
    }
    if stream.end == "gap" { precondition(next < stream.changes.last!.seq) }
    if stream.end == "live" { precondition(stream.payload?.seq == next) }
    if stream.end == "reset" {
        precondition(stream.payload?.reason == "cursor_expired")
        cursor = nil
    } else {
        cursor = next
        titles += pending
    }
}
for write in trace.writes {
    var pending: UUID? = write.mutation.mutationId
    for reply in write.responses {
        precondition(pending == write.mutation.mutationId)
        if reply.status == 0 {
            answers.append("unconfirmed")
            continue
        }
        guard let body = reply.body else { fatalError("Missing answer") }
        if reply.status == 200, body.mutationId == pending, let result = body.outcome,
           result.status == "conflict", let field = result.conflicts.first {
            answers.append(["conflict", field.current, field.attempted].joined(separator: ":"))
        } else if reply.status == 422, let detail = body.detail, let code = body.code {
            let known = code == "validation_failed" ? code : "internal_error"
            answers.append("failed:" + known + ":" + detail)
        } else {
            fatalError("Unexpected answer")
        }
        pending = nil
    }
    precondition(pending == nil)
}
precondition(loads == trace.snapshots.count && cursor == trace.expected.seq)
precondition(titles == trace.expected.titles && answers == trace.expected.answers)
print("Swift sync trace passed")
