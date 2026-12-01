# The cask for a personal tap (github.com/heilcheng/homebrew-fis, as Casks/fis.rb).
# fis is ad-hoc signed and not notarized, so homebrew/cask will not take it.
# scripts/release.sh prints the sha256 for each release.
cask "fis" do
  version "0.1.0"
  sha256 "REPLACE_WITH_SHA256_FROM_RELEASE_SH"

  url "https://github.com/heilcheng/fis/releases/download/v#{version}/fis-#{version}-arm64.zip"
  name "fis"
  desc "Native Mac browser written in Rust, private by default"
  homepage "https://github.com/heilcheng/fis"

  depends_on arch: :arm64
  depends_on macos: ">= :tahoe"

  app "fis.app"

  # The download is pinned by its sha256 above, so clear the quarantine flag that
  # would otherwise send people to System Settings to open an unnotarized app.
  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/fis.app"]
  end

  zap trash: [
    "~/Library/Containers/io.github.heilcheng.fis",
  ]
end
