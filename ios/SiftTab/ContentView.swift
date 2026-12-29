import SwiftUI
import WebKit

struct BrowserTab: Identifiable {
    let id = UUID()
    var urlString: String
    var title: String = "New Tab"
    var isPrivate: Bool = false
}

struct ContentView: View {
    @State private var tabs: [BrowserTab] = [BrowserTab(urlString: "https://duckduckgo.com")]
    @State private var activeTabIndex: Int = 0
    @State private var addressText: String = "https://duckduckgo.com"
    @State private var showTabs: Bool = false
    @State private var httpsOnly: Bool = true
    @State private var canGoBack: Bool = false
    @State private var canGoForward: Bool = false
    @State private var reloadTrigger: Int = 0

    private var currentURL: URL? {
        guard tabs.indices.contains(activeTabIndex) else { return nil }
        return normalizeURL(tabs[activeTabIndex].urlString, httpsOnly: httpsOnly)
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                TextField("Search or enter URL", text: $addressText, onCommit: {
                    navigate(to: addressText)
                })
                .textFieldStyle(.roundedBorder)
                .autocapitalization(.none)
                .disableAutocorrection(true)

                if let ytId = extractYouTubeID(from: addressText) {
                    Button("Lite") {
                        navigate(to: "https://www.youtube-nocookie.com/embed/\(ytId)?autoplay=1")
                    }
                    .font(.caption.bold())
                    .padding(.horizontal, 8)
                    .padding(.vertical, 5)
                    .background(Color.teal.opacity(0.2))
                    .foregroundColor(.teal)
                    .cornerRadius(6)
                }

                Button(action: { showTabs = true }) {
                    Text("\(tabs.count)")
                        .font(.caption.bold())
                        .padding(.horizontal, 8)
                        .padding(.vertical, 5)
                        .background(Color(.secondarySystemBackground))
                        .cornerRadius(6)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)

            if let url = currentURL {
                SiftWebView(
                    url: url,
                    isPrivate: tabs[activeTabIndex].isPrivate,
                    reloadTrigger: reloadTrigger,
                    canGoBack: $canGoBack,
                    canGoForward: $canGoForward,
                    onURLChange: { newUrl in
                        addressText = newUrl
                        tabs[activeTabIndex].urlString = newUrl
                    }
                )
            } else {
                Spacer()
                Text("SiftTab for iOS")
                    .font(.title.bold())
                    .foregroundColor(.teal)
                Spacer()
            }

            HStack {
                Spacer()
                Button("←") { /* wired via WKWebView coordinator */ }.disabled(!canGoBack)
                Spacer()
                Button("→") {}.disabled(!canGoForward)
                Spacer()
                Button("↻") { reloadTrigger += 1 }
                Spacer()
                Button("+") {
                    tabs.append(BrowserTab(urlString: "https://duckduckgo.com"))
                    activeTabIndex = tabs.count - 1
                    addressText = tabs[activeTabIndex].urlString
                }
                Spacer()
            }
            .font(.title3)
            .padding(.vertical, 8)
            .background(Color(.secondarySystemBackground))
        }
        .sheet(isPresented: $showTabs) {
            NavigationView {
                List {
                    ForEach(Array(tabs.enumerated()), id: \.element.id) { idx, tab in
                        Button(action: {
                            activeTabIndex = idx
                            addressText = tab.urlString
                            showTabs = false
                        }) {
                            HStack {
                                VStack(alignment: .leading) {
                                    Text(tab.isPrivate ? "Private · \(tab.title)" : tab.title).font(.headline)
                                    Text(tab.urlString).font(.caption).foregroundColor(.secondary).lineLimit(1)
                                }
                                Spacer()
                                if idx == activeTabIndex {
                                    Image(systemName: "checkmark").foregroundColor(.teal)
                                }
                            }
                        }
                    }
                }
                .navigationTitle("Tabs (\(tabs.count))")
            }
        }
    }

    private func navigate(to raw: String) {
        guard let url = normalizeURL(raw, httpsOnly: httpsOnly) else { return }
        tabs[activeTabIndex].urlString = url.absoluteString
        addressText = url.absoluteString
    }
}

private func normalizeURL(_ raw: String, httpsOnly: Bool) -> URL? {
    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !trimmed.isEmpty else { return nil }
    let lower = trimmed.lowercased()
    if lower.hasPrefix("javascript:") || lower.hasPrefix("data:text/html") || lower.hasPrefix("file:") {
        return nil
    }
    if lower.hasPrefix("https://") {
        return URL(string: trimmed)
    }
    if lower.hasPrefix("http://") {
        if httpsOnly && !lower.hasPrefix("http://localhost") && !lower.hasPrefix("http://127.0.0.1") {
            return URL(string: "https://" + trimmed.dropFirst(7))
        }
        return URL(string: trimmed)
    }
    if !trimmed.contains(" ") && trimmed.contains(".") {
        return URL(string: (httpsOnly ? "https://" : "http://") + trimmed)
    }
    let encoded = trimmed.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? ""
    return URL(string: "https://duckduckgo.com/?q=\(encoded)")
}

private func extractYouTubeID(from raw: String) -> String? {
    let pattern = "(?:youtube\\.com/(?:watch\\?.*?v=|shorts/|live/)|youtu\\.be/)([A-Za-z0-9_-]{11})"
    guard let regex = try? NSRegularExpression(pattern: pattern, options: .caseInsensitive) else { return nil }
    let range = NSRange(raw.startIndex..., in: raw)
    guard let match = regex.firstMatch(in: raw, range: range),
          let idRange = Range(match.range(at: 1), in: raw) else { return nil }
    return String(raw[idRange])
}

struct SiftWebView: UIViewRepresentable {
    let url: URL
    let isPrivate: Bool
    let reloadTrigger: Int
    @Binding var canGoBack: Bool
    @Binding var canGoForward: Bool
    let onURLChange: (String) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> WKWebView {
        let cfg = WKWebViewConfiguration()
        cfg.websiteDataStore = isPrivate ? .nonPersistent() : .default()
        let wv = WKWebView(frame: .zero, configuration: cfg)
        wv.navigationDelegate = context.coordinator
        wv.allowsBackForwardNavigationGestures = true
        wv.load(URLRequest(url: url))
        return wv
    }

    func updateUIView(_ uiView: WKWebView, context: Context) {
        if context.coordinator.lastReload != reloadTrigger {
            context.coordinator.lastReload = reloadTrigger
            uiView.reload()
        } else if uiView.url != url {
            uiView.load(URLRequest(url: url))
        }
    }

    final class Coordinator: NSObject, WKNavigationDelegate {
        let parent: SiftWebView
        var lastReload: Int = 0
        init(_ parent: SiftWebView) { self.parent = parent }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            parent.canGoBack = webView.canGoBack
            parent.canGoForward = webView.canGoForward
            if let u = webView.url?.absoluteString {
                parent.onURLChange(u)
            }
        }
    }
}
