# ZSATC KDP Tracker — native iOS (SwiftUI)

No Amazon login. No password ever. No scraping. You import your own KDP report CSV
(KDP Reports > download/export CSV) or add sales by hand. Data stays on your iPhone.

## Features
- Dashboard: total royalties, units, this month
- Monthly goal progress
- Royalties-by-day chart (Swift Charts), royalties by book
- CSV import (flexible KDP headers, quoted fields)
- Add sale by hand, delete entries
- 70% ebook royalty calculator ($9.99 or under, never 35%)
- Sample data on first launch, glitch neon blue/red, dark

## Get the IPA (E-Sign)
1. In ZSATC-Hub on github.com: Add file > Create new file > `.github/workflows/build-kdp-ipa.yml`, paste contents of `build-kdp-ipa.yml` in this folder (GitHub App cannot push workflow files). Logo is `logo.png.b64`, workflow restores it as AppIcon.
2. Actions tab > "Build Unsigned IPA (E-Sign)" > Run workflow.
3. Download artifact `ZSATCKDPTracker-unsigned-ipa`, unzip, sign `ZSATCKDPTracker-unsigned.ipa` in E-Sign, install.
4. Keep AppleJr anti-revoke DNS on.

## Build locally
Open `ZSATCKDPTracker.xcodeproj` in Xcode 15+, iOS 17+, run.

Bundle ID: `com.zsatc.kdptracker`
