import SwiftUI
import Charts
import UniformTypeIdentifiers

// MARK: - Models (local only, no account, no password, no Amazon login)
struct SaleEntry: Identifiable, Codable, Hashable {
    var id = UUID()
    var date: Date
    var book: String
    var format: String // eBook / Paperback / Hardcover
    var units: Int
    var royalty: Double
    var price: Double
}
struct TrackerData: Codable {
    var entries: [SaleEntry] = []
    var monthlyGoal: Double = 100
}

final class TrackerStore: ObservableObject {
    @Published var data = TrackerData() { didSet { save() } }
    private var fileURL: URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("zsatc-kdp.json")
    }
    init() {
        if let raw = try? Data(contentsOf: fileURL),
           let decoded = try? JSONDecoder().decode(TrackerData.self, from: raw) {
            data = decoded
        } else { data = TrackerData(entries: Self.sample, monthlyGoal: 100) }
    }
    private func save() {
        if let raw = try? JSONEncoder().encode(data) { try? raw.write(to: fileURL, options: .atomic) }
    }
    var totalRoyalty: Double { data.entries.reduce(0) { $0 + $1.royalty } }
    var totalUnits: Int { data.entries.reduce(0) { $0 + $1.units } }
    var thisMonth: Double {
        let cal = Calendar.current
        return data.entries.filter { cal.isDate($0.date, equalTo: Date(), toGranularity: .month) }
            .reduce(0) { $0 + $1.royalty }
    }
    var byBook: [(String, Double)] {
        Dictionary(grouping: data.entries, by: \.book)
            .map { ($0.key, $0.value.reduce(0) { $0 + $1.royalty }) }
            .sorted { $0.1 > $1.1 }
    }
    var byDay: [(Date, Double)] {
        let cal = Calendar.current
        return Dictionary(grouping: data.entries) { cal.startOfDay(for: $0.date) }
            .map { ($0.key, $0.value.reduce(0) { $0 + $1.royalty }) }
            .sorted { $0.0 < $1.0 }
    }
    func importCSV(_ text: String) -> Int {
        // Handles KDP report exports + simple CSVs. Flexible headers:
        // date/title|book/format/units|quantity/royalty/price (any order, extra cols ignored)
        let rows = CSV.parse(text)
        guard rows.count > 1 else { return 0 }
        let head = rows[0].map { $0.lowercased() }
        func col(_ names: [String]) -> Int? { head.firstIndex { h in names.contains { h.contains($0) } } }
        let cDate = col(["date", "day"]), cBook = col(["title", "book", "name"]),
            cFmt = col(["format", "type"]), cUnits = col(["units", "quantity", "sold", "orders"]),
            cRoy = col(["royalty", "earnings", "income"]), cPrice = col(["price", "list"])
        let fmts = ["yyyy-MM-dd", "MM/dd/yyyy", "M/d/yyyy", "dd/MM/yyyy", "yyyy/MM/dd"]
        var added = 0
        for row in rows.dropFirst() {
            func get(_ i: Int?) -> String { i.flatMap { row.indices.contains($0) ? row[$0] : nil } ?? "" }
            let book = get(cBook).trimmingCharacters(in: .whitespaces)
            let royalty = Double(get(cRoy).filter { "0123456789.-".contains($0) }) ?? 0
            guard !book.isEmpty, royalty != 0 || cUnits != nil else { continue }
            var date = Date()
            for f in fmts { let df = DateFormatter(); df.dateFormat = f
                if let d = df.date(from: get(cDate).trimmingCharacters(in: .whitespaces)) { date = d; break } }
            data.entries.append(SaleEntry(date: date, book: book,
                format: get(cFmt).isEmpty ? "eBook" : get(cFmt),
                units: Int(get(cUnits).filter { $0.isNumber }) ?? 1,
                royalty: royalty,
                price: Double(get(cPrice).filter { "0123456789.".contains($0) }) ?? 0))
            added += 1
        }
        return added
    }
    static var sample: [SaleEntry] {
        let cal = Calendar.current; let today = Date()
        let books = [("The Night We Saved Christmas", "eBook", 9.99),
                     ("The Night We Saved Christmas", "Paperback", 14.99),
                     ("The Little Blue Backpack", "eBook", 9.99)]
        return (0..<14).map { i in
            let b = books[i % books.count]
            let units = (i % 3) + 1
            let royalty = b.1 == "eBook" ? b.2 * 0.70 * Double(units) : b.2 * 0.60 * Double(units)
            return SaleEntry(date: cal.date(byAdding: .day, value: -i, to: today)!,
                             book: b.0, format: b.1, units: units,
                             royalty: (royalty * 100).rounded() / 100, price: b.2)
        }
    }
}

enum CSV {
    static func parse(_ text: String) -> [[String]] {
        var rows: [[String]] = []; var row: [String] = []; var field = ""; var quoted = false
        var chars = Array(text); chars.append("\n"); var i = 0
        while i < chars.count {
            let c = chars[i]
            if quoted {
                if c == "\"" { if i + 1 < chars.count && chars[i + 1] == "\"" { field.append("\""); i += 1 } else { quoted = false } }
                else { field.append(c) }
            } else if c == "\"" { quoted = true }
            else if c == "," || c == "\t" || c == ";" { row.append(field); field = "" }
            else if c == "\n" || c == "\r" {
                if c == "\r" && i + 1 < chars.count && chars[i + 1] == "\n" { i += 1 }
                row.append(field); field = ""
                if row.contains(where: { !$0.isEmpty }) { rows.append(row) }; row = []
            } else { field.append(c) }
            i += 1
        }
        return rows
    }
}

// MARK: - UI
let neonBlue = Color(red: 0, green: 0.9, blue: 1)
let neonRed = Color(red: 1, green: 0.09, blue: 0.27)
let bg = Color(red: 0.02, green: 0.02, blue: 0.08)
func money(_ v: Double) -> String { String(format: "$%.2f", v) }

struct ContentView: View {
    @EnvironmentObject var store: TrackerStore
    @State private var showImport = false
    @State private var showAdd = false
    @State private var message = ""
    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text("ZSATC KDP TRACKER").font(.system(size: 28, weight: .black, design: .rounded))
                        .foregroundStyle(LinearGradient(colors: [neonBlue, neonRed], startPoint: .leading, endPoint: .trailing))
                    Text("Local only. No Amazon login. No password ever. Import your KDP report CSV.")
                        .font(.caption).foregroundStyle(.gray)
                    HStack(spacing: 12) {
                        StatCard(title: "ROYALTIES", value: money(store.totalRoyalty), color: neonBlue)
                        StatCard(title: "UNITS", value: "\(store.totalUnits)", color: neonRed)
                        StatCard(title: "THIS MONTH", value: money(store.thisMonth), color: .green)
                    }
                    goalCard
                    chartCard
                    bookCard
                    entriesCard
                    calculatorCard
                    if !message.isEmpty { Text(message).font(.footnote).foregroundStyle(neonBlue) }
                }.padding()
            }
            .background(bg.ignoresSafeArea())
            .navigationTitle("ZSATC")
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { showImport = true } label: { Label("Import CSV", systemImage: "square.and.arrow.down") }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button { showAdd = true } label: { Label("Add Sale", systemImage: "plus") }
                }
            }
            .fileImporter(isPresented: $showImport, allowedContentTypes: [.commaSeparatedText, .plainText, .data]) { result in
                if case .success(let url) = result,
                   url.startAccessingSecurityScopedResource(),
                   let text = try? String(contentsOf: url, encoding: .utf8) {
                    let n = store.importCSV(text)
                    message = n > 0 ? "Imported \(n) rows 🔥" : "No rows found — check the CSV headers."
                    url.stopAccessingSecurityScopedResource()
                }
            }
            .sheet(isPresented: $showAdd) { AddSaleView() }
        }
    }
    var goalCard: some View {
        Card(title: "MONTHLY GOAL") {
            let pct = store.data.monthlyGoal > 0 ? min(store.thisMonth / store.data.monthlyGoal, 1) : 0
            ProgressView(value: pct).tint(neonBlue)
            HStack {
                Text("\(money(store.thisMonth)) / \(money(store.data.monthlyGoal))")
                Spacer()
                Stepper("Goal", value: $store.data.monthlyGoal, in: 10...10000, step: 10).labelsHidden()
            }.font(.footnote)
        }
    }
    var chartCard: some View {
        Card(title: "ROYALTIES BY DAY") {
            Chart(store.byDay, id: \.0) { day, value in
                BarMark(x: .value("Day", day, unit: .day), y: .value("Royalty", value))
                    .foregroundStyle(LinearGradient(colors: [neonBlue, neonRed], startPoint: .bottom, endPoint: .top))
            }.frame(height: 180)
        }
    }
    var bookCard: some View {
        Card(title: "BY BOOK") {
            ForEach(store.byBook, id: \.0) { book, value in
                HStack { Text(book).lineLimit(1); Spacer(); Text(money(value)).bold().foregroundStyle(neonBlue) }
                    .font(.subheadline)
            }
        }
    }
    var entriesCard: some View {
        Card(title: "SALES (swipe in list to delete)") {
            ForEach(store.data.entries.sorted { $0.date > $1.date }.prefix(20)) { e in
                HStack {
                    VStack(alignment: .leading) {
                        Text(e.book).font(.subheadline).lineLimit(1)
                        Text("\(e.date.formatted(date: .abbreviated, time: .omitted)) • \(e.format) • x\(e.units)")
                            .font(.caption).foregroundStyle(.gray)
                    }
                    Spacer(); Text(money(e.royalty)).bold()
                    Button(role: .destructive) { store.data.entries.removeAll { $0.id == e.id } } label: {
                        Image(systemName: "trash").font(.caption)
                    }
                }
            }
        }
    }
    var calculatorCard: some View {
        Card(title: "70% EBOOK MATH") { RoyaltyCalc() }
    }
}

struct RoyaltyCalc: View {
    @State private var price = 9.99
    @State private var units = 10.0
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack { Text("Price"); Spacer(); Text(money(price)).bold() }
            Slider(value: $price, in: 0.99...9.99, step: 0.01).tint(neonBlue)
            HStack { Text("Units"); Spacer(); Text("\(Int(units))").bold() }
            Slider(value: $units, in: 1...500, step: 1).tint(neonRed)
            Text("Per sale at 70%: \(money(price * 0.70))  •  Total: \(money(price * 0.70 * units))")
                .font(.headline).foregroundStyle(.green)
            Text("KDP ebooks: 70% only at $9.99 or under. Never 35%.").font(.caption).foregroundStyle(.gray)
        }.font(.subheadline)
    }
}

struct AddSaleView: View {
    @EnvironmentObject var store: TrackerStore
    @Environment(\.dismiss) var dismiss
    @State private var book = ""
    @State private var format = "eBook"
    @State private var units = 1
    @State private var price = 9.99
    var royalty: Double { price * (format == "eBook" ? 0.70 : 0.60) * Double(units) }
    var body: some View {
        NavigationStack {
            Form {
                TextField("Book title", text: $book)
                Picker("Format", selection: $format) {
                    ForEach(["eBook", "Paperback", "Hardcover"], id: \.self) { Text($0) }
                }
                Stepper("Units: \(units)", value: $units, in: 1...1000)
                HStack { Text("Price $"); TextField("9.99", value: $price, format: .number).keyboardType(.decimalPad) }
                Text("Royalty: \(money(royalty))").bold().foregroundStyle(.green)
                Button("Save Sale") {
                    guard !book.isEmpty else { return }
                    store.data.entries.append(SaleEntry(date: Date(), book: book, format: format,
                        units: units, royalty: (royalty * 100).rounded() / 100, price: price))
                    dismiss()
                }
            }.navigationTitle("Add Sale")
        }
    }
}

struct Card<Content: View>: View {
    let title: String; @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.caption.bold()).foregroundStyle(neonBlue)
            content
        }.padding().frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.white.opacity(0.06)).clipShape(RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(neonBlue.opacity(0.35)))
    }
}
struct StatCard: View {
    let title: String; let value: String; let color: Color
    var body: some View {
        VStack(spacing: 4) {
            Text(title).font(.caption2.bold()).foregroundStyle(.gray)
            Text(value).font(.headline.bold()).foregroundStyle(color).lineLimit(1).minimumScaleFactor(0.6)
        }.padding(.vertical, 12).frame(maxWidth: .infinity)
        .background(Color.white.opacity(0.06)).clipShape(RoundedRectangle(cornerRadius: 14))
    }
}
