# Native apps: first evaluation

Migrated from Linear (`Tonaris: native apps` initiative and document `Native apps: first evaluation`).

**Desktop decision, 28 December 2026 (#719).** The native desktop app uses `tonaris-core` and `tonaris-sync` directly (TS-29). The iOS and Android apps could reuse their local collection logic and sync engine through UniFFI. This leaves the N0–N3 plans below unchanged.

## Initiative summary

Native iOS and Android apps for Tonaris, on the same API as the web app (PRD section 2.2; TS-01, TS-28, TS-29, TS-30).

**Planned on 14 November 2026.** The decisions are at the top of the document "Native apps: first evaluation". The document "Native apps: how releasing works" explains the store side for a first release.

## What the apps are

Separate native apps: Swift 6 and SwiftUI on iOS 26 and later, Kotlin and Jetpack Compose on Android 16 and later. They browse your collection and Shared with me, search, open share links, and work offline from a local copy. Saving is limited to adding albums from a streaming app's Share menu, or a pasted link, to Unsorted, then "Add to list…". Everything else stays on the web.

## Projects, in order

1. **N0 Native foundations:** developer accounts, native sign-in, the API description, app links, the review account, shared test data and the specs.
2. **N1 iOS app:** built first, ends with members on TestFlight.
3. **N2 Android app:** follows iOS, ends with members on Google Play's closed test.
4. **N3 Native public release:** not planned yet. The apps stay on the test tracks until it is.

**Start with** [#522 (TON-237)](https://github.com/zunh-dev/tonaris/issues/522)**,** the developer accounts: identity checks take days.

---

A rough first look at how hard native iOS and Android apps would be, how much of the current design they would change, and how complicated they would get. Evaluated on 4 November 2026, against `main` at `3dd52e7`. The creator made the decisions on 14 November 2026; they come first below, and the evaluation follows unchanged.

## Decisions (14 November 2026)

The creator answered the open questions while planning projects N0 to N3.

 1. **Technology:** separate native apps, as TS-29 says. Swift 6 and SwiftUI, Kotlin and Jetpack Compose, built with the newest SDKs (iOS 27, Android 17), with nothing older: no UIKit screens, XML layouts or Java. React Native and Expo were not chosen.
 2. **Minimum versions:** iOS 26 and Android 16.
 3. **Phone scope:** between A and B.
    * Reading as on mobile web: the collection, Shared with me, search, the album sheet, sort and grouping.
    * Share links (`/s/…`) open in the app, for guests too.
    * Saving only through the Share menu or a pasted link. The album goes to Unsorted at once, and the result offers "Add to list…".
    * No other editing (not C). Approvals, account settings and sharing stay on the web.
 4. **Offline:** reading only. The apps keep the last-synced collection; saving needs a connection.
 5. **Developer accounts:** individual, under the creator's [zunh.dev](<http://zunh.dev>) brand, on a new [zunh.dev](<http://zunh.dev>) address, so they can hold other apps later. The App Store shows the creator's legal name as the seller; Google Play shows "[zunh.dev](<http://zunh.dev>)" plus the legal name and country.
 6. **Distribution:** TestFlight and Google Play's closed test only, for now. Going public is project N3, not planned yet.
 7. **Look:** each platform's own components (Liquid Glass, Material 3 Expressive) with Tonaris accents.
 8. **Devices:** phones first, with adaptive layouts for iPad, tablets and foldables.
 9. **Order:** iOS first, then Android.
10. **Push notifications:** not in this plan. Nothing in the chosen scope needs them.

Added while planning: the stores' reviewers can't receive email codes, so one review account signs in with a fixed code set on the API ([#545 (TON-261)](https://github.com/zunh-dev/tonaris/issues/545)).

## In short

**Moderate.** The API was built with native apps in mind, so the backend and the overall structure are mostly ready. The cost is in two places:

* The sync engine and some business logic, which today run in the browser in TypeScript, have to be rewritten once in Swift and once in Kotlin.
* There's a product decision to make about what phones are allowed to do. That decision affects the size of the apps more than the visual design does.

## Already in place (helps both apps)

* **One API for every client.** It became a separate service because native apps were planned (TS-01). The sync protocol is written up in `docs/api/sync-protocol.md` and doesn't assume a browser. Writes can be retried safely, the live change stream resumes from where it left off, and there's a test suite a native client can be checked against (TS-28).
* **The phone layout already works like a native app.** DS-110 uses drill-down screens, a top bar with Back, bottom sheets and full-screen search. That maps almost directly onto iOS and Android navigation.
* **Many recent phone fixes go away natively.** [#422 (TON-135)](https://github.com/zunh-dev/tonaris/issues/422) (iOS 26 top-edge blur), [#424 (TON-137)](https://github.com/zunh-dev/tonaris/issues/424) (Android stuck sync leader), [#426 (TON-139)](https://github.com/zunh-dev/tonaris/issues/426) (pull to refresh) and [#444 (TON-157)](https://github.com/zunh-dev/tonaris/issues/444) (scroll restore) were all workarounds for phone browsers. Native apps get this behaviour from the system.

## Work needed before either app (server side, done once)

1. **Native sign-in doesn't exist yet.** Today the API rejects every app token on `/v1` (`apps/api/src/auth/plugin.ts`). TS-30 already plans what it needs:
   * pre-registered app clients;
   * access tokens accepted by `/v1`;
   * refresh tokens that rotate;
   * sign-in redirects that open the app.
2. **The API description is hard for code generators to read.** TS-29 plans to generate the Swift and Kotlin API code from `apps/api/openapi/v1.json`. That file is 367 KB with only 5 named schemas. It has 16 places where a value can take one of several shapes, and none of them say which shape it is. Generated code would be awkward, and the Kotlin generator handles this poorly. The fix is to name the mutation, change and outcome schemas, and mark which field tells their shapes apart. What the API sends doesn't change.
3. **App-link files on the web host** (Apple's `apple-app-site-association`, Android's `assetlinks.json`). These let share links (`/s/…`), approval links and sign-in redirects open the app.
4. **Stricter API compatibility.** Installed apps can't be forced to update, so TS-09's minimum 6-month window for retiring old API versions starts to matter for real.
5. **Optional: push notifications** for approvals and invitations. This would be new server work, using Apple's and Google's push services.

## How much of the design needs rethinking

* **Visuals: a little.** Colors, type sizes and spacing carry over as values. Every component has to be rebuilt in SwiftUI or Jetpack Compose, following each platform's own conventions. For example, the "Mine | Shared" switch might become a tab bar on iOS and a bottom bar on Android.
* **Scope: a lot. This is the real rethink.** X-04 makes edits desktop-only "in the browser", and the PRD leaves native mobile apps unspecified (section 2.2).
  * A browse-only native app offers little over the installed web app. You'd mainly get instant and offline opening, and a smoother feel.
  * The most useful native feature for a music saver is the **share sheet**: in Spotify, tap Share → Tonaris, and the album is saved. That's an edit (`album.capture`). Its follow-up questions (which album was meant, missing details) would need a design that fits a small share sheet.
  * *Since 14 November 2026:* [#521 (TON-236)](https://github.com/zunh-dev/tonaris/issues/521) brings share-sheet saving into Unsorted to the web app first. Android's installed app can take shared links (Web Share Target), but Safari on iPhone can't, so on iPhone it needs a Shortcut or this initiative's share extension.
* **Offline use.** PRD section 2.3 requires a connection for the web app. A native app keeps the collection in a local database anyway, so offline browsing and search come almost free. Offline writes are where conflicts and the full set of write states (pending, failed, conflict, unconfirmed) reach the phone.

### The size depends on scope

| Scope | Includes | Size per platform |
| -- | -- | -- |
| A. Same as mobile web | Sign-in, collection, folders, lists, Unsorted, Shared, album sheet, search, view options, approvals, share links | Moderate |
| B. A + share-sheet saving, "Add to list" | Queue of pending writes, write results, follow-up questions | About +50% |
| C. B + editing on the phone | Rename, move, fields, reordering, conflict review | Large, close to the desktop app |

### The two heaviest technical pieces (both platforms)

* **The sync engine.** The web's is about 4,100 lines (`apps/web/src/client/sync`). Some of it is browser-only (coordination between tabs, IndexedDB), and the read side is maybe a third of the rest. The hard part is writes: the pending-write queue, conflict handling, and resending after a follow-up question (`resubmit.ts` alone is 549 lines).
* **Logic that runs in the browser today.** The web uses about 1,500 lines of `packages/domain` locally: search normalization and ranking, sorting and grouping, manual order, and service links. Each has to be rewritten in Swift and in Kotlin and give exactly the same results. The shared test-data file used for search (`packages/domain` fixture `search.json`) is the way to keep the versions in step. The same should be added for sorting and grouping.

## iOS

**Difficulty:** moderate for scope A, moderate-to-high with the share sheet.

* **Building blocks.** SwiftUI gives the drill-down navigation, search, sheets that stop at set heights (the 92% album sheet), pull to refresh, and iOS 26's Liquid Glass look for free. The local database could be GRDB or SwiftData. Login tokens go in the Keychain.
* **Sign-in.** Apple's built-in sign-in sheet (`ASWebAuthenticationSession`). It can return to the app through a normal `https` link on iOS 17.4 and later, as TS-30 asks.
* **Sync.** iOS has no built-in client for the live change stream, but a small reader is about 100 lines. iOS suspends apps within seconds of leaving the screen. So the stream runs only while the app is open and resumes from its last position, as the protocol already expects.
* **Share sheet: the fiddliest iOS part.** It's a separate piece of the app with tight memory limits. It has to share login tokens and the pending-write queue with the main app. It also has to decide whether follow-up questions are answered there or passed to the app.
* **Code generation.** Apple's generator copes with the unlabelled shapes, but the names come out unreadable until the schemas are named.
* **App Store** (check the current rules before relying on these):
  * $99 a year.
  * Review needs a demo account, since sign-up is invite-only.
  * If the app lets people join, it must also let them delete their account in the app. The API already supports deletion.
  * An individual developer account shows the owner's legal name as the seller. An organization account needs a D-U-N-S number. This matters for the rule that providers use Tonaris-only accounts.

## Android

**Difficulty:** moderate for scope A, moderate-to-high with the share sheet. It needs more testing than iOS.

* **Building blocks.** Kotlin, Jetpack Compose and Material 3 have the same parts: navigation, bottom sheets, search bar, pull to refresh. The local database could be Room or SQLDelight. Login tokens go in the Android Keystore.
* **Sign-in.** A browser tab opened by the app (Custom Tabs, for example through the AppAuth library), returning to the app through a verified link.
* **Sync.** OkHttp can read the live stream. The app has to cope with Android closing it in the background and restoring it, by reloading from the local database. WorkManager can send queued writes when the connection comes back.
* **Share sheet: simpler than on iOS.** It's a normal screen of the app that accepts shared links, so saving reuses the app's own code.
* **Code generation: the weak spot.** The Kotlin generator handles the unlabelled shapes badly. Plan to name the schemas first, or hand-write those models in Kotlin.
* **Device variety.** Many screen sizes and foldables, edge-to-edge screens (required for apps targeting Android 15), the back gesture with its preview, and large text settings. This means more test passes than on iOS.
* **Google Play** (check the current rules before relying on these):
  * $25 once.
  * New personal developer accounts must run a closed test with at least 12 testers for 14 days before going public. An invite-only service could simply stay on a closed track.
  * An organization account also needs a D-U-N-S number.

## One choice that changes the size

The tech spec picks Swift and Kotlin (TS-29). But much of the client logic is already TypeScript: the domain code, the Zod schemas and most of the sync engine.

A single app built with React Native and Expo could reuse `packages/domain` and much of `client/sync` almost unchanged, for both platforms. That would roughly halve the work, and remove the risk of three versions drifting apart. The cost is a less native feel, and the iOS share sheet would still need some Swift.

If the goal is a store app that saves albums from the share sheet, rather than the best possible feel on each platform, React Native and Expo is the better route.

## Decisions to make first

1. **Phone scope:** A, B or C. This also decides how X-04 applies to native apps.
2. **Technology:** Swift and Kotlin as TS-29 says, or one React Native and Expo app.
3. **Offline use:** reading only, or queued writes too (PRD section 2.3).
4. **Developer accounts:** individual or organization, for both stores.
5. **Push notifications:** wanted for approvals and invitations, or not.
