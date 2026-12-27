# Homebrew Cask template for Back Pain't (arm64 / x64)
# NOTE: The sha256 values below match the v1.2.1 portable ZIP release.
# Update `version` and `sha256` after cutting the first release that packages
# `Back Pain't.app` inside BackPaint-macos-{arm64,x64}.zip.
cask "back-paint" do
  arch arm: "arm64", intel: "x64"

  version "1.2.1"
  sha256 arm:   "f26d8829a1b68ce7bdd7c691ec8efd5f9bc69dd3443f91a444244a9674e1f574",
         intel: "5f306b5bc7c72eaa7e02435b7c500b6a00aa7b3842bf1351ddeae9c378f442e2"

  url "https://github.com/Tiendat99/BackPaint/releases/download/v#{version}/BackPaint-macos-#{arch}.zip"
  name "Back Pain't"
  desc "Desktop wallpaper manager with gentle, game-safe posture breaks"
  homepage "https://github.com/Tiendat99/BackPaint"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: ">= :monterey"

  app "Back Pain't.app"
  binary "#{appdir}/Back Pain't.app/Contents/MacOS/BackPaint"

  zap trash: [
    "~/Library/Application Support/BackPaint",
    "~/Library/LaunchAgents/com.backpaint.app.plist",
    "~/Pictures/BackPaint Favorites",
  ]
end
