import SwiftUI

/// One optional, reversible data pack. A mod cannot run code or edit game files.
struct ModSettings: View {
    @AppStorage("customPack") private var pack = Data()
    @AppStorage("packOn") private var packOn = false
    @State private var importing = false
    @State private var invalid = false
    private let lake = Data(##"{"version":1,"name":"Lake","palette":["#effeed","#83eacc","#327cab","#052849"],"voxel":true,"zoom":125,"tilt":38}"##.utf8)
    struct Info: Decodable { let name: String }
    var body: some View {
        Section {
            if let info = try? JSONDecoder().decode(Info.self, from: pack) {
                Toggle(info.name, isOn: $packOn)
            }
            Button("Use Lake preset") { apply(lake) }
            Button("Import JSON mod") { importing = true }
        } header: { Text("Mods") } footer: {
            Text("One active mod can override the palette, camera, skin and rules. Switch it off to return to your own settings.")
        }
        .sheet(isPresented: $importing) {
            SavePicker { result in
                importing = false
                switch result {
                case .success(let data?): apply(data)
                case .success(nil): break
                case .failure: invalid = true
                }
            }
        }
        .alert("Unsupported mod", isPresented: $invalid) { Button("OK") {} } message: {
            Text("Choose a Retold version 1 JSON mod up to 8 KB. Your settings are unchanged.")
        }
    }
    private func apply(_ data: Data) {
        guard Session.validMod(data) else { invalid = true; return }
        pack = data
        packOn = true
    }
}
