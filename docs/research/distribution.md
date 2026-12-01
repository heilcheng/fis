# Distributing fis without a paid Apple Developer Program membership

Research date: 2026-12-01. fis is a native Rust/AppKit browser, App Sandbox entitlements, ad-hoc signed today (`codesign -s -`), macOS 26, Apple silicon only. I flag below what I confirmed in a source and what is my own inference. Nothing here was tested on a clean machine yet, and the step-by-step list at the end includes that test.

## 0. The short version

There is no free route to a notarized, Gatekeeper-clean app. Notarization and Developer ID signing need the paid program ([Apple forums thread on notarizing without $99](https://origin-devforums.apple.com/forums/thread/121113), [Apple Developer ID page](https://developer.apple.com/support/developer-id)). So the honest plan is to ship ad-hoc signed, tell people exactly how to open it, and give them a way to verify what they downloaded. The quarantine flag is the whole story: Gatekeeper only judges files that carry it.

## 1. What Gatekeeper does to an ad-hoc signed download

Apple silicon will not run an arm64 binary with no signature at all, so ad-hoc signing is the minimum that makes fis launch. It is not trust. An ad-hoc signature has no identity behind it and is not notarization.

Gatekeeper acts when a file carries the `com.apple.quarantine` extended attribute. Browsers, AirDrop and Mail set it. An app built locally and never downloaded has no flag and just runs, which is why `cargo build` output works on my machine ([Eclectic Light, living without notarization](https://eclecticlight.co/2024/10/01/living-without-notarization/)).

For a flagged app that is not notarized, macOS 15 and 26 block the first launch. Since Sequoia, Control-click then Open (and right-click Open) no longer offers a bypass. Apple documents the replacement in its Mac User Guide ([Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac)), and the change is covered by [iDownloadBlog](https://www.idownloadblog.com/2024/08/07/apple-macos-sequoia-gatekeeper-change-install-unsigned-apps-mac/) and [a trozware write-up](https://dev.to/trozware/app-permissions-on-macos-sequoia-5dgo).

Exact user steps, as I understand them for macOS 15 and 26:

1. Drag fis.app into /Applications and double-click it. A dialog says it cannot be verified. Click Done (not Move to Trash).
2. Open System Settings, then Privacy & Security, and scroll to the Security section.
3. Find the line saying fis was blocked, and click Open Anyway.
4. Authenticate with Touch ID or the admin password.
5. A final dialog asks again. Click Open. After this one-time exception, fis opens normally.

The Open Anyway button only appears for a short while after a blocked attempt, so the user has to try to open the app first, then go to Settings. Eclectic Light reports the chain as warning, second warning, then authentication.

The other option is `xattr -dr com.apple.quarantine /Applications/fis.app`, which skips the first-run check entirely. Only sensible if the user trusts the source. There is also a reader report in the Eclectic Light comments that an app with a damaged signature (for example after editing Info.plist post-signing) gets no Open Anyway button at all, and re-signing ad hoc fixes it. So: always re-run `codesign` after touching anything inside the bundle.

I did not rely on `spctl --master-disable`. Sources disagree on whether it still works on Sequoia and it weakens the whole machine, so I will not recommend it.

## 2. Homebrew

### homebrew/cask (the official tap)

Not a viable home for fis. The [Acceptable Casks policy](https://docs.brew.sh/Acceptable-Casks) says Gatekeeper-assessable apps must pass Homebrew's Gatekeeper checks and must not require Gatekeeper to be disabled or bypassed. [Homebrew 5.0.0](https://workbrew.com/blog/what-homebrew-5-0-0-means-for-your-mac-fleet) deprecated casks that are not signed and notarized, with removal from the official tap by September 2026, and deprecated the `--quarantine` / `--no-quarantine` flags, so Homebrew no longer helps skip warnings. A [TomatoBar issue](https://github.com/ivoronin/TomatoBar/issues/102) shows a real cask scheduled to be disabled on 2026-09-01 for exactly this reason. One source says the flag was dropped in 4.7 and another says deprecated in 5.0, so I would check the current release notes rather than quote a version. I found no post-September report confirming mass removals, but the policy is clear, so I would not submit fis.

### Self-hosted tap

A personal tap (repo `heilcheng/homebrew-fis`, then `brew tap heilcheng/fis` and `brew install --cask fis`) is not subject to the official policy. Homebrew deprecated the flag but a cask can still run its own code. Example, with the sha256 filled in per release:

```ruby
cask "fis" do
  version "0.1.0"
  sha256 "REPLACE_WITH_SHA256_OF_ZIP"

  url "https://github.com/heilcheng/fis/releases/download/v#{version}/fis-#{version}-arm64.zip"
  name "fis"
  desc "Native macOS browser written in Rust"
  homepage "https://github.com/heilcheng/fis"

  depends_on arch: :arm64
  depends_on macos: ">= :tahoe"

  app "fis.app"

  # Ad-hoc signed, not notarized. Clear quarantine so first launch works.
  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/fis.app"],
                   sudo: false
  end

  zap trash: [
    "~/Library/Application Support/fis",
    "~/Library/Caches/fis",
    "~/Library/Preferences/fis.plist",
  ]
end
```

Is the postflight acceptable? In a personal tap, yes, Homebrew will not stop it, but the tradeoffs are mine to be honest about. The user is already trusting my repo and my release asset by running brew install, and the sha256 pins the exact zip, so the quarantine removal does not add a new trust step the way a blind `curl | sh` does. What it does remove is Apple's malware check on first launch, which for an ad-hoc app was only a warning anyway. I would say so in the README. Whether `depends_on macos: ">= :tahoe"` is the right symbol depends on the brew version, so run `brew audit --cask` on it before publishing. The [NoopApp HOMEBREW.md](https://raw.githubusercontent.com/NoopApp/noop/master/docs/HOMEBREW.md) is an example of another project documenting the same situation.

## 3. GitHub Releases, DMG or zip, and install scripts

Plain path: a GitHub Release with `fis-<version>-arm64.zip` (or a DMG) plus a `SHA256SUMS` file. A zip made with `ditto -c -k --keepParent fis.app fis.zip` preserves the bundle correctly. A DMG adds a nicer drag-to-Applications experience but is no more trusted. A browser download of either gets quarantined, so users see the Section 1 flow.

Do curl downloads get the quarantine flag? No. Apple's own engineers say Unix tools such as curl and scp do not quarantine what they fetch ([Apple Developer Forums, notarized app starts via curl but not via browser](https://developer.apple.com/forums/thread/706273); [Apple Community thread on curl bypassing Gatekeeper](https://discussions.apple.com/thread/256200611)). Malware like Shlayer and CoinTicker used this, so MITRE tracks it as [T1553.001](https://attack.mitre.org/techniques/T1553/001). That means an app fetched by an install script with curl normally launches without any prompt, and the explicit `xattr -dr` line in a script is only needed if something upstream (a browser-downloaded archive, a mounted DMG copy) already added the flag. Using `xattr -dr` anyway is harmless and defensive.

A `curl | sh` installer would look like this, and I would write it to be short and readable:

```sh
#!/bin/sh
set -eu
V="${FIS_VERSION:-0.1.0}"
URL="https://github.com/heilcheng/fis/releases/download/v$V/fis-$V-arm64.zip"
SUMS="https://github.com/heilcheng/fis/releases/download/v$V/SHA256SUMS"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
curl -fsSL "$URL" -o "$T/fis.zip"
curl -fsSL "$SUMS" -o "$T/SHA256SUMS"
(cd "$T" && grep "fis-$V-arm64.zip" SHA256SUMS | sed 's/fis-.*/fis.zip/' | shasum -a 256 -c -)
ditto -x -k "$T/fis.zip" "$T/out"
rm -rf /Applications/fis.app
mv "$T/out/fis.app" /Applications/fis.app
xattr -dr com.apple.quarantine /Applications/fis.app 2>/dev/null || true
```

Security tradeoffs I accept or reject:

- `curl | sh` runs whatever the URL serves at that moment. HTTPS protects the transport, not the content. The checksum above only helps if SHA256SUMS comes from a different trust path, and here both come from the same GitHub release, so it mostly detects corruption, not a compromised repo. Pin a version and tell people they can read the script first.
- Skipping the quarantine prompt means no first-launch Gatekeeper/XProtect check. For an ad-hoc app that prompt was not verifying me anyway, but it was a deliberate speed bump.
- I would offer the script as an option, not the only path, and put the manual Open Anyway steps first for people who prefer them.

## 4. Does ad-hoc signing break anything for a browser?

What I confirmed versus what I infer:

- **App Sandbox entitlements.** The sandbox entitlements (`com.apple.security.app-sandbox`, network client, and so on) are not restricted entitlements, so an ad-hoc signature can carry them and the sandbox is enforced. Restricted ones (for example iCloud, push, Apple Pay, keychain-access-groups with a team prefix, `com.apple.developer.*` managed entitlements) need a provisioning profile and fail validation on ad-hoc builds; a [Mozilla bug](https://bugzilla.mozilla.org/show_bug.cgi?id=1871447) shows the kernel rejecting a signature whose restricted entitlements do not match. I could not find a source that settles sandbox behavior directly, so this part is my inference from Apple's model and needs a test.
- **Keychain.** The default per-app keychain item access works for an ad-hoc app, but the access control is tied to the code signature identity. An ad-hoc signature's identity is the code hash, so every rebuilt or updated version looks like a different app and macOS may re-prompt for keychain access, and items created by an older build can become inaccessible. Sharing items through a keychain access group needs a team ID, so that is unavailable. I found no source for this in my searches, so treat it as inference to test.
- **WebKit.** WKWebView's helper processes are Apple's own signed system processes, so ad-hoc signing the host app does not affect them. Anything the app embeds itself (a WebKit extension appex, XPC helpers) must be signed with the same ad-hoc signature, signed inside out, and the entitlements need to match on every nested bundle. I did not find a source about this.
- **Default browser registration.** Apple's documentation says a browser declares `http` and `https` in `CFBundleURLTypes` ([Preparing your app to be the default browser](https://developer.apple.com/documentation/xcode/preparing-your-app-to-be-the-default-browser)). Chromium's plist shows the same pattern ([app-Info.plist](https://chromium.googlesource.com/chromium/src/+/lkgr/chrome/app/app-Info.plist)). The `com.apple.developer.web-browser` managed entitlement turned up in my searches, but it is documented for iOS and iPadOS, and I believe macOS does not require it, which I should confirm by running `defaults`/Launch Services on a test machine. There is also a [Mozilla report](https://bugzilla.mozilla.org/show_bug.cgi?id=1921535) of the default-browser change not sticking for links, so test clicking a link in Mail after setting it.
- **Sparkle.** Sparkle's own documentation warns that the system may refuse to load the framework in an ad-hoc signed app unless library validation is relaxed for debug builds ([Sparkle docs](https://sparkle-project.org/documentation/)). The maintainer says Sparkle's own test app uses EdDSA signing plus ad-hoc signing ([Sparkle discussion 2401](https://github.com/sparkle-project/Sparkle/discussions/2401)), so it works in practice. EdDSA (the `sign_update` or `generate_appcast` tools) needs no Apple account, it is just a key pair I generate. Two cautions: Sparkle supports rotating but not removing EdDSA keys, so the key must be present from the first release, and a Rust app would have to embed Sparkle.framework and a bundle with matching ad-hoc signatures. I have not seen a source confirming how Sparkle's code-signing continuity check treats two ad-hoc builds, so test update installs end to end before promising auto-update. A simpler fallback for v0.x is an in-app "check for updates" that only reads the GitHub Releases API and opens the page, plus `brew upgrade`.

## 5. Free alternatives

- **Notarization:** no free path. Apple's forums confirm a free Apple ID can get an Apple Development certificate but notarization is refused ([thread](https://origin-devforums.apple.com/forums/thread/121113)). Gatekeeper only accepts Developer ID signatures for general distribution. The Mac App Store also requires the paid membership (Apple's [distribution overview](https://developer.apple.com/macos/distribution) frames it as Apple-hosted and sandboxed; I did not find a page quoting the fee for the Mac App Store specifically, but the Program covers both). A free Personal Team certificate only works on the developer's own machines.
- **Build from source.** A locally built app is never quarantined and runs freely. For a developer audience, `cargo install` or a `make app` script is the cleanest zero-prompt path, and users can audit what they run.
- **Examples of unsigned or ad-hoc Mac apps and their wording.** Many open-source apps tell users to use Open Anyway or run the `xattr` command, and some are [described in this survey of skipping Gatekeeper](https://dev.to/apoorvdarshan/shipping-a-native-swift-mac-app-via-npm-to-skip-gatekeeper-38cd) (distribution via npm, which uses a non-browser download and therefore no quarantine). The TomatoBar thread above and the [Magenta Realtime distribution notes](https://magenta.github.io/magenta-realtime/apps/distributing.html) show the same pattern of documenting the steps. I did not audit specific README texts closely, so I am citing the pattern, not quoting wording.
- **Sponsored or fee-waived access.** Not researched. Apple has a fee waiver for nonprofits, schools and governments, which does not apply to me.

## 6. Recommendation

The safest practical path, while the repo goes from private to public:

1. Keep building ad hoc, but sign inside out (helpers first, app last) and run `codesign --verify --deep --strict` plus `spctl -a -vv` as a smoke test in the release script. Never modify the bundle after signing.
2. Cut releases only from tagged commits, as `fis-<version>-arm64.zip` made with `ditto`, plus a `SHA256SUMS` file. Optionally also publish a GitHub build attestation from Actions so people can verify the artifact came from the repo's workflow.
3. Test on a clean Apple silicon user account on macOS 26: download via Safari, run the Section 1 steps, set as default browser, click a link in Mail, sign into a site and check keychain, quit and relaunch, then install a second build over the first.
4. While the repo is private, share builds with named testers only, and have them use the manual steps. Do not build the curl script yet.
5. Make the repo public with the README below. Put the personal tap `heilcheng/homebrew-fis` up as the main convenient install, using the cask above, and the install script as an optional second route.
6. Add auto-update last. Start with a GitHub-releases check, and only add Sparkle with EdDSA after the update-over-update test in step 3 passes. Generate the EdDSA key before the first public release and back it up outside the repo.
7. Revisit the paid membership if people ask for it. Notarization and Developer ID would remove every prompt above, and it is the only thing that does.

### README install text

> **Install**
>
> fis is not signed with an Apple Developer ID and is not notarized, because I do not pay for an Apple Developer Program membership. macOS will warn you the first time you open it. The source is public, so you can also build it yourself.
>
> **Homebrew (recommended)**
> ```
> brew tap heilcheng/fis
> brew install --cask fis
> ```
> The cask checks the download hash, then removes the quarantine flag so fis opens without a warning. If you would rather keep the warning, download the zip by hand.
>
> **Manual**
> 1. Download `fis-<version>-arm64.zip` from Releases and check it with `shasum -a 256 -c SHA256SUMS`.
> 2. Move `fis.app` to /Applications and open it. macOS will say it cannot verify it. Click Done.
> 3. Open System Settings, Privacy & Security, scroll to Security, click Open Anyway next to fis, and authenticate. Click Open on the last dialog. You only do this once.
> 4. Or, if you trust this download, run `xattr -dr com.apple.quarantine /Applications/fis.app`.
>
> Requires macOS 26 and Apple silicon. Control-click then Open no longer works on macOS 15 and later, so the Settings route above is the one to use.

## Sources not fully verified

- Homebrew deprecation timing: only secondary sources (Workbrew, GitHub issues) plus the Acceptable Casks page, which had no calendar date. Check the Homebrew release notes.
- Sections 4 on sandbox, keychain and nested WebKit helpers are inference and need the clean-machine test in recommendation step 3.
- The exact wording of the Open Anyway dialogs may differ slightly on macOS 26.
