import Foundation

struct TreeData: Codable {
    let dataset: Dataset
    let layout: Layout
}

struct Dataset: Codable {
    let format: String
    let source: String
    let title: String
    let persons: [Person]
    let families: [Family]
    let documents: [DocumentItem]
}

struct DateValue: Codable, Hashable {
    let day: Int?
    let month: Int?
    let year: Int?
    let day2: Int?
    let month2: Int?
    let year2: Int?
    let kind: String
    let text: String
    let sort: Int64

    var yearText: String? {
        if let y = year { return String(y) }
        if let y2 = year2 { return String(y2) }
        return nil
    }
}

struct FieldValue: Codable, Hashable {
    let label: String
    let value: String
}

struct EventItem: Codable, Identifiable {
    let id: Int64
    let title: String
    let gedcom: String
    let date: DateValue?
    let place: String?
    let description: String
    let note: String
    let photos: [Int64]
    let fields: [FieldValue]
    let role: String?

    var hasDetails: Bool {
        date != nil || place != nil || !description.isEmpty || !note.isEmpty || !fields.isEmpty || !photos.isEmpty
    }
}

struct Person: Codable, Identifiable {
    let id: Int64
    let sex: String
    let surname: String
    let givenName: String
    let patronymic: String
    let altSurname: String
    let displayName: String
    let birth: DateValue?
    let death: DateValue?
    let birthPlace: String?
    let deathPlace: String?
    let occupation: String
    let phone: String
    let email: String
    let note: String
    let extra: [FieldValue]
    let events: [EventItem]
    let photos: [Int64]
    let father: Int64?
    let mother: Int64?
    let spouses: [Int64]
    let children: [Int64]
    let siblings: [Int64]

    var shortName: String {
        let s = [surname, givenName].filter { !$0.isEmpty }.joined(separator: " ")
        return s.isEmpty ? "Персона #\(id)" : s
    }

    /// «10.12.1854 – 1991» или одна из дат.
    var lifespanText: String {
        let b = birth?.text ?? ""
        let d = death?.text ?? ""
        switch (b.isEmpty, d.isEmpty) {
        case (false, false): return "\(b) – \(d)"
        case (false, true): return "род. \(b)"
        case (true, false): return "ум. \(d)"
        default: return ""
        }
    }

    var isMale: Bool { sex == "M" }
    var isFemale: Bool { sex == "F" }
}

struct Family: Codable, Identifiable {
    let id: Int64
    let husband: Int64?
    let wife: Int64?
    let children: [Int64]
    let marriage: EventItem?
}

struct DocumentItem: Codable, Identifiable {
    let id: Int64
    let fileName: String
}

struct LaidOutNode: Codable, Identifiable {
    let id: Int64
    let x: Double
    let y: Double
    let generation: Int
}

struct Layout: Codable {
    let nodeWidth: Double
    let nodeHeight: Double
    let width: Double
    let height: Double
    let nodes: [LaidOutNode]
    let focus: Int64?
}

struct FFIEnvelope: Codable {
    let ok: Bool
    let data: TreeData?
    let error: String?
}
