import SwiftUI

struct OpenSourceLicensesView: View {
    @State private var expandedIDs: Set<String> = []

    var body: some View {
        List(OpenSourceLicenses.all) { lib in
            VStack(alignment: .leading, spacing: 8) {
                Button {
                    if expandedIDs.contains(lib.id) {
                        expandedIDs.remove(lib.id)
                    } else {
                        expandedIDs.insert(lib.id)
                    }
                } label: {
                    HStack {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(lib.name)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.primary)
                            Text("\(lib.author) · \(lib.license)")
                                .font(.caption)
                                .foregroundStyle(Color("AccentColor"))
                        }
                        Spacer()
                        Image(systemName: expandedIDs.contains(lib.id) ? "chevron.up" : "chevron.down")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                    }
                }
                .buttonStyle(.plain)

                if expandedIDs.contains(lib.id) {
                    Divider()
                    Text(lib.url)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                    Text(lib.notice)
                        .font(.system(.caption2, design: .monospaced))
                        .foregroundStyle(.secondary)
                }
            }
            .padding(.vertical, 4)
        }
        .navigationTitle(L10n.openSourceLicenses)
        .navigationBarTitleDisplayMode(.inline)
    }
}
