import SwiftUI

struct PeopleScreen: View {
    @EnvironmentObject private var store: TreeStore
    @Binding var showImporter: Bool
    @State private var query = ""
    @State private var showSettings = false

    private var people: [Person] {
        guard let tree = store.tree else { return [] }
        let all = tree.dataset.persons
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return all }
        return all.filter { p in
            p.displayName.lowercased().contains(q)
                || p.altSurname.lowercased().contains(q)
                || p.lifespanText.lowercased().contains(q)
        }
    }

    var body: some View {
        NavigationStack {
            List(people) { p in
                NavigationLink(value: p.id) {
                    PersonRow(person: p)
                }
            }
            .listStyle(.plain)
            .searchable(text: $query, prompt: "Имя, фамилия, год")
            .navigationTitle("Люди (\(people.count))")
            .navigationDestination(for: Int64.self) { id in
                PersonDetailView(personId: id)
            }
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button {
                        showImporter = true
                    } label: {
                        Image(systemName: "folder.badge.plus")
                    }
                    .accessibilityLabel("Импорт")
                }
                ToolbarItem(placement: .primaryAction) {
                    Button {
                        showSettings = true
                    } label: {
                        Image(systemName: "gearshape")
                    }
                    .accessibilityLabel("Настройки")
                }
            }
        }
        .sheet(isPresented: $showSettings) {
            SettingsView()
        }
    }
}

struct PersonRow: View {
    let person: Person

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: person.isMale ? "person.fill" : person.isFemale ? "person.fill" : "questionmark.circle")
                .font(.system(size: 15))
                .foregroundStyle(person.isMale ? Color.blue : person.isFemale ? Color.pink : Color.gray)
                .frame(width: 28, height: 28)
                .background(Color.white.opacity(0.08), in: Circle())
            VStack(alignment: .leading, spacing: 2) {
                Text(person.displayName)
                    .font(.body)
                    .lineLimit(1)
                if !person.lifespanText.isEmpty {
                    Text(person.lifespanText)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        }
        .padding(.vertical, 2)
    }
}
