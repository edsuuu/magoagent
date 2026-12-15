// A picture of the chat shown big (chat/viewer.rs, chat/media.rs): a click on one in the conversation or in the box opens
// it over the whole chat. ChatView keeps which one (`PictureZoom`, in the environment); a window without a title bar has
// no room for a sheet, so it is drawn inside the chat.
import AppKit
import SwiftUI

/// The picture shown big in this chat, nil when none.
@MainActor @Observable final class PictureZoom {
    var path: String?
}

/// The ground dimmed, the picture fitted (never past its own size), its name and size over it; a click anywhere, × or
/// Esc closes it.
struct PictureViewer: View {
    let path: String
    /// Room at the right of its bar for the window's buttons over the chat (ChatView's `headerEnd`).
    var trailing: CGFloat = 0
    let close: () -> Void

    var body: some View {
        ZStack {
            // a click anywhere closes it: the ground is the button, what is over it lets the click through
            Button(action: close) { Color.black.opacity(0.88) }
                .buttonStyle(.plain)
                .accessibilityLabel("Fechar imagem")
            VStack(spacing: 12) {
                HStack(spacing: 8) {
                    Text(name).font(.app(14)).foregroundStyle(Color(rgb: 0xececec)).lineLimit(1)
                    if let size = pixels { Text(size).font(.app(13)).foregroundStyle(Color(rgb: 0x9a9a9a)) }
                    Spacer().allowsHitTesting(false)
                    Button(action: close) {
                        Image(systemName: "xmark").font(.system(size: 13, weight: .bold)).foregroundStyle(Color(rgb: 0xececec))
                            .frame(width: 30, height: 30)
                            .background(Circle().fill(Color.white.opacity(0.12)))
                    }
                    .buttonStyle(.hand)
                    .keyboardShortcut(.cancelAction)
                    .help("Fechar (Esc)")
                }
                .padding(.trailing, trailing)
                if let image = Picture.load(path) {
                    Image(nsImage: image)
                        .resizable()
                        .scaledToFit()
                        .frame(maxWidth: image.size.width, maxHeight: image.size.height)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .allowsHitTesting(false)
                } else {
                    Text("Imagem ilegível").font(.app(13)).foregroundStyle(Color(rgb: 0x9a9a9a)).frame(maxHeight: .infinity)
                }
            }
            .padding(20)
        }
        .transition(.opacity)
    }

    /// The file's name; a picture of the conversation, which Rust wrote under a hash (snapshot.rs `picture_file`), is just
    /// "Imagem".
    private var name: String {
        let file = URL(fileURLWithPath: path).lastPathComponent
        return file.hasPrefix("magoagent-chat-") ? "Imagem" : file
    }

    /// "1280 × 800", the picture's own pixels.
    private var pixels: String? {
        guard let rep = Picture.load(path)?.representations.first, rep.pixelsWide > 0 else { return nil }
        return "\(rep.pixelsWide) × \(rep.pixelsHigh)"
    }
}
