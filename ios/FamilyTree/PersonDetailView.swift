import SwiftUI
import UniformTypeIdentifiers

enum PhotoPickTarget: Equatable {
    case add
    case addToEvent(Int64)
    case replace(Int64)
}

struct PersonDetailView: View {
    @EnvironmentObject private var store: TreeStore
    let personId: Int64
    @State private var viewerDocId: Int64?
    @State private var showPhotoPicker = false
    @State private var photoPickTarget: PhotoPickTarget = .add
    @State private var photoError: String?
    @State private var pendingDeleteDocId: Int64?

    var body: some View {
        Group {
            if let person = store.person(personId) {
                content(for: person)
            } else {
                Text("Персона не найдена")
                    .foregroundStyle(.secondary)
            }
        }
        .task(id: personId) {
            // Отладка: SIMCTL_CHILD_FTR_PHOTO=<docId> — сразу открыть фото на весь экран
            if let raw = ProcessInfo.processInfo.environment["FTR_PHOTO"], let id = Int64(raw) {
                viewerDocId = id
            }
        }
    }

    @ViewBuilder
    private func content(for p: Person) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                header(p)
                relations(p)
                eventsSection(p)
                if !p.note.isEmpty {
                    card("Заметка") {
                        Text(p.note)
                            .font(.callout)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                if !p.photos.isEmpty {
                    card("Фотографии (\(p.photos.count))") {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 3), spacing: 8) {
                            ForEach(p.photos, id: \.self) { docId in
                                ZStack(alignment: .topTrailing) {
                                    Button {
                                        viewerDocId = docId
                                    } label: {
                                        PhotoThumb(docId: docId, size: 96)
                                            // Звёздочка поверх самой миниатюры: фото выбрано основным
                                            .overlay(alignment: .topLeading) {
                                                if store.mainPhotoDocId(for: p) == docId {
                                                    Image(systemName: "star.fill")
                                                        .font(.system(size: 11, weight: .bold))
                                                        .foregroundStyle(Color(red: 1.0, green: 0.84, blue: 0.25))
                                                        .shadow(color: .black.opacity(0.7), radius: 2)
                                                        .padding(5)
                                                }
                                            }
                                    }
                                    .buttonStyle(.plain)
                                    Menu {
                                        Button {
                                            pickPhoto(.replace(docId))
                                        } label: {
                                            Label("Заменить фото…", systemImage: "photo.on.rectangle")
                                        }
                                        Button(role: .destructive) {
                                            pendingDeleteDocId = docId
                                        } label: {
                                            Label("Удалить фото…", systemImage: "trash")
                                        }
                                    } label: {
                                        Image(systemName: "ellipsis")
                                            .font(.system(size: 11, weight: .bold))
                                            .foregroundStyle(.white)
                                            .frame(width: 24, height: 24)
                                            .background(Color.black.opacity(0.65), in: Circle())
                                            .padding(4)
                                    }
                                    .menuIndicator(.hidden)
                                    .buttonStyle(.plain)
                                    .fixedSize()
                                    .help("Заменить фото")
                                }
                                .contextMenu {
                                    Button {
                                        pickPhoto(.replace(docId))
                                    } label: {
                                        Label("Заменить фото…", systemImage: "photo.on.rectangle")
                                    }
                                    Button(role: .destructive) {
                                        pendingDeleteDocId = docId
                                    } label: {
                                        Label("Удалить фото…", systemImage: "trash")
                                    }
                                }
                            }
                            Button {
                                pickPhoto(.add)
                            } label: {
                                VStack(spacing: 4) {
                                    Image(systemName: "plus")
                                        .font(.title3)
                                    Text("Добавить")
                                        .font(.caption)
                                }
                                .frame(width: 96, height: 96)
                                .foregroundStyle(.secondary)
                                .background(Color.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 10))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                } else {
                    card("Фотографии") {
                        Button {
                            pickPhoto(.add)
                        } label: {
                            Label("Добавить фото…", systemImage: "plus")
                                .font(.callout)
                        }
                        .buttonStyle(.plain)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .padding(16)
        }
        .background(Color(white: 0.05))
        .navigationTitle(p.shortName)
        .inlineNavTitle()
        .fileImporter(
            isPresented: $showPhotoPicker,
            allowedContentTypes: [.image],
            allowsMultipleSelection: false
        ) { result in
            switch result {
            case .success(let urls):
                if let url = urls.first { applyPhotoPick(url) }
            case .failure(let error):
                photoError = "Выбор файла не удался: \(error.localizedDescription)"
            }
        }
        .alert(
            "Ошибка",
            isPresented: Binding(get: { photoError != nil }, set: { if !$0 { photoError = nil } })
        ) {
            Button("OK", role: .cancel) { photoError = nil }
        } message: {
            Text(photoError ?? "")
        }
        .confirmationDialog(
            "Удалить фото?",
            isPresented: Binding(
                get: { pendingDeleteDocId != nil },
                set: { if !$0 { pendingDeleteDocId = nil } }
            ),
            titleVisibility: .visible
        ) {
            Button("Удалить", role: .destructive) {
                if let id = pendingDeleteDocId { deletePhoto(id) }
                pendingDeleteDocId = nil
            }
            Button("Отмена", role: .cancel) { pendingDeleteDocId = nil }
        } message: {
            Text("Файл и запись в базе будут удалены из импортированной копии древа.")
        }
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button {
                    store.toggleFavorite(p.id)
                    print("FTR favorite: \(store.favoritePersonId.map(String.init) ?? "nil")")
                    fflush(stdout)
                } label: {
                    Image(systemName: store.isFavorite(p.id) ? "star.fill" : "star")
                }
                .accessibilityLabel(store.isFavorite(p.id) ? "Снять избранную персону" : "Сделать персону избранной")
            }
        }
        .photoViewer(item: $viewerDocId, personId: personId)
    }

    // MARK: - Правка фото

    private func pickPhoto(_ target: PhotoPickTarget) {
        photoPickTarget = target
        showPhotoPicker = true
    }

    private func applyPhotoPick(_ url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer { if accessed { url.stopAccessingSecurityScopedResource() } }
        do {
            switch photoPickTarget {
            case .add:
                try store.addPhoto(personId: personId, from: url)
            case .addToEvent(let eventId):
                try store.addPhotoToEvent(eventId: eventId, from: url)
            case .replace(let docId):
                try store.replacePhoto(docId: docId, with: url)
            }
        } catch {
            photoError = "Не удалось сохранить фото: \(error.localizedDescription)"
        }
    }

    private func deletePhoto(_ docId: Int64) {
        do {
            try store.deletePhoto(docId: docId)
            if viewerDocId == docId { viewerDocId = nil }
        } catch {
            photoError = "Не удалось удалить фото: \(error.localizedDescription)"
        }
    }

    // MARK: - Шапка

    @ViewBuilder
    private func header(_ p: Person) -> some View {
        HStack(alignment: .top, spacing: 14) {
            if let first = store.mainPhotoDocId(for: p) {
                Button {
                    viewerDocId = first
                } label: {
                    PhotoThumb(docId: first, size: 92)
                }
                .buttonStyle(.plain)
            } else {
                ZStack {
                    Circle().fill(personColor(p).opacity(0.35))
                    Text(initials(p))
                        .font(.title3.bold())
                        .foregroundStyle(.white)
                }
                .frame(width: 92, height: 92)
            }
            VStack(alignment: .leading, spacing: 4) {
                Text(p.displayName)
                    .font(.title3.bold())
                    .fixedSize(horizontal: false, vertical: true)
                if !p.lifespanText.isEmpty {
                    Text(p.lifespanText)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                if !p.altSurname.isEmpty {
                    Text("другая фамилия: \(p.altSurname)")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if !p.occupation.isEmpty {
                    Text(p.occupation)
                        .font(.caption)
                }
                if let bp = p.birthPlace, !bp.isEmpty {
                    Label(bp, systemImage: "mappin.and.ellipse")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if let dp = p.deathPlace, !dp.isEmpty {
                    Label(dp, systemImage: "mappin.and.ellipse")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if !p.phone.isEmpty || !p.email.isEmpty {
                    Text([p.phone, p.email].filter { !$0.isEmpty }.joined(separator: " · "))
                        .font(.caption2)
                        .foregroundStyle(.tertiary)
                }
            }
            if !p.extra.isEmpty {
                Spacer(minLength: 12)
                // «Дополнительно» — сверху справа от основной информации
                VStack(alignment: .trailing, spacing: 4) {
                    ForEach(p.extra, id: \.self) { f in
                        HStack(alignment: .top, spacing: 6) {
                            Text(f.label + ":")
                                .foregroundStyle(.secondary)
                            Text(f.value)
                        }
                        .font(.caption)
                        .multilineTextAlignment(.trailing)
                    }
                }
                .frame(maxWidth: 240, alignment: .trailing)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    // MARK: - Родственники

    @ViewBuilder
    private func relations(_ p: Person) -> some View {
        let hasRelatives = p.father != nil || p.mother != nil
            || !p.siblings.isEmpty || !p.spouses.isEmpty || !p.children.isEmpty
        if hasRelatives {
            card("Семья") {
                FamilyTreeView(person: p)
                    .frame(maxWidth: .infinity, alignment: .center)
            }
        }
    }

    // MARK: - События

    private func visibleEvents(_ p: Person) -> [EventItem] {
        p.events.filter { ev in
            let role = ev.role ?? ""
            if role == "Отец" || role == "Мать" || role == "Участник" || role == "Женщина" && ev.gedcom == "BIRT" {
                return false
            }
            if role == "Мужчина" && ev.gedcom == "BIRT" {
                return false
            }
            return ev.hasDetails || !ev.title.isEmpty
        }
        .sorted { a, b in
            // Хронологически по дате (sort из ядра), события без даты — в конец
            let sa = a.date?.sort ?? Int64.max
            let sb = b.date?.sort ?? Int64.max
            if sa != sb { return sa < sb }
            return a.id < b.id
        }
    }

    @ViewBuilder
    private func eventsSection(_ p: Person) -> some View {
        let items = visibleEvents(p)
        if !items.isEmpty {
            card("События (\(items.count))") {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(items.enumerated()), id: \.element.id) { idx, ev in
                        HStack(alignment: .top, spacing: 10) {
                            timelineGutter(hasDate: ev.date != nil)
                            EventRow(event: ev, onPhoto: { viewerDocId = $0 }, onAddPhoto: { pickPhoto(.addToEvent(ev.id)) })
                                .padding(.bottom, idx == items.count - 1 ? 0 : 16)
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    /// Левая полоса таймлайна: вертикальная линия и засечка напротив даты события.
    private func timelineGutter(hasDate: Bool) -> some View {
        ZStack(alignment: .topLeading) {
            Rectangle()
                .fill(Color.white.opacity(0.18))
                .frame(width: 2)
                .frame(maxHeight: .infinity)
                .padding(.leading, 5)
            Rectangle()
                .fill(hasDate ? Color.green.opacity(0.95) : Color.white.opacity(0.35))
                .frame(width: hasDate ? 12 : 8, height: 2.5)
                .cornerRadius(1)
                .offset(y: 10)
        }
        .frame(width: 18)
    }

    // MARK: - Вспомогательное

    private func card<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.headline)
            content()
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 14))
    }

    private func personColor(_ p: Person) -> Color {
        p.isMale ? Color.blue : p.isFemale ? Color.pink : Color.gray
    }

    private func initials(_ p: Person) -> String {
        let a = p.surname.first.map(String.init) ?? ""
        let b = p.givenName.first.map(String.init) ?? ""
        let s = a + b
        return s.isEmpty ? "?" : s
    }
}

struct EventRow: View {
    @EnvironmentObject private var store: TreeStore
    let event: EventItem
    let onPhoto: (Int64) -> Void
    var onAddPhoto: (() -> Void)? = nil

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            // Название и дата
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(event.title)
                    .font(.subheadline.weight(.semibold))
                if let date = event.date {
                    Text(date.text)
                        .font(.subheadline)
                        .foregroundStyle(.green)
                }
                Spacer()
                if let role = event.role, !role.isEmpty {
                    Text(role)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                }
            }

            // Под ними слева: фотографии столбцом (следующие — под первой),
            // рядом узкая полоска с «+», затем место, затем комментарий
            HStack(alignment: .top, spacing: 10) {
                if !event.photos.isEmpty {
                    VStack(spacing: 6) {
                        ForEach(event.photos, id: \.self) { docId in
                            Button {
                                onPhoto(docId)
                            } label: {
                                PhotoThumb(docId: docId, size: 72)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                if let onAddPhoto {
                    Button {
                        onAddPhoto()
                    } label: {
                        Image(systemName: "plus")
                            .font(.caption.weight(.bold))
                            .foregroundStyle(.secondary)
                            .frame(width: 20, height: event.photos.isEmpty ? 72 : 72)
                            .background(Color.white.opacity(0.07), in: RoundedRectangle(cornerRadius: 6))
                            .overlay(RoundedRectangle(cornerRadius: 6).stroke(Color.white.opacity(0.12), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .help("Добавить фото к событию")
                }

                VStack(alignment: .leading, spacing: 4) {
                    if let place = event.place, !place.isEmpty {
                        Label(place, systemImage: "mappin.and.ellipse")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    if !event.description.isEmpty {
                        Text(event.description)
                            .font(.callout)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    ForEach(event.fields, id: \.self) { f in
                        Text("\(f.label): \(f.value)")
                            .font(.caption)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    if !event.note.isEmpty {
                        Text(event.note)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

extension Int64: @retroactive Identifiable {
    public var id: Int64 { self }
}