# Native apps: how releasing works

Migrated from Linear document `Native apps: how releasing works`.

How the Tonaris apps get from the repository to a member's phone, for someone releasing a mobile app for the first time. Written on 14 November 2026. Each step below is an issue; when you start one, I give numbered steps checked against Apple's and Google's pages that day, and record them in docs/native-release.md (to be created during release setup).

## In short

Tonaris delivers its apps through the stores only. Every build goes up to Apple or Google first, signed with a key that proves it's yours, and they deliver it to the people you allow. iPhones can't install apps any other way; Android could, but the Play Store gives members automatic updates.

* **iPhone:** Xcode builds the app and uploads it to **App Store Connect**. **TestFlight** delivers it to testers. You and anyone in your App Store Connect team get builds at once ("internal testing"). Everyone else ("external testing") waits for Apple's **Beta App Review** on the first build of each version.
* **Android:** a signed **app bundle** (`.aab`) goes up to **Play Console**, onto a **track**. The internal testing track reaches a small list of people within minutes. The closed testing track reaches a larger group after Google's review.

## The order

| Step | Issue | When | Waiting time |
| -- | -- | -- | -- |
| 1. Developer accounts | [#522 (TON-237)](https://github.com/zunh-dev/tonaris/issues/522) | Now | Identity checks: one to several days |
| 2. Privacy notice covers the apps | [#527 (TON-242)](https://github.com/zunh-dev/tonaris/issues/527) | Before step 3 | None |
| 3. Register the apps with Apple and Google | [#544 (TON-260)](https://github.com/zunh-dev/tonaris/issues/544), [#561 (TON-277)](https://github.com/zunh-dev/tonaris/issues/561) | After 1 and 2 | Minutes |
| 4. Builds to your own phone | [#546 (TON-262)](https://github.com/zunh-dev/tonaris/issues/546), [#562 (TON-278)](https://github.com/zunh-dev/tonaris/issues/562) | As soon as sign-in works, then all through development | Minutes per build |
| 5. Open to members | [#547 (TON-263)](https://github.com/zunh-dev/tonaris/issues/547), [#563 (TON-279)](https://github.com/zunh-dev/tonaris/issues/563) | When the app is finished and checked | Apple: about a day; Google: a few days the first time |

## Words you'll meet

* **Bundle ID / application ID:** the app's permanent name inside the stores: `app.tonaris` on both. It can never be changed after the first upload.
* **Signing:** proof that a build comes from you. On iPhone, Xcode manages the certificates and profiles itself. On Android, Google keeps the key that signs what people install (Play App Signing), and you keep an **upload key** that proves uploads come from you.
* **App Privacy (Apple) and Data safety (Google):** forms describing what data the app collects. Answered from the privacy notice.
* **Review account:** an account the stores' reviewers sign in with ([#545 (TON-261)](https://github.com/zunh-dev/tonaris/issues/545)), because they can't receive our email codes.
* **Tracks (Google):** internal, closed, open and production. Tonaris uses internal (you) and closed (members). Production is N3.

## Who does what

* **You:** anything behind your login: identity checks, payments, legal agreements, the store forms, and choices about public names and wording.
* **Me:** the code, the build settings, the automation, the exact steps for you, and docs/native-release.md (to be created during release setup).

## Costs

* Apple Developer Program: $99 a year.
* Google Play Console: $25 once.
* Automatic builds: Xcode Cloud includes 25 hours a month with the Apple membership, and GitHub Actions is free on a public repository. Both are confirmed with you before being turned on.

## Things that catch first-timers

* **The upload key.** Losing the Android upload key means asking Google to reset it, which takes days. It lives in your password manager, with a backup.
* **Agreements.** Apple and Google publish new terms now and then. Until you accept them in App Store Connect or Play Console, uploads are blocked. The fix is one click, but the error can be confusing.
* **TestFlight builds expire after 90 days.** Members need a new build at least that often.
* **The review account must keep working.** If its fixed code is removed or its data is emptied, the next review fails.
* **Yearly rule changes.** From April 2027 Apple accepts only builds made with the iOS 27 SDK. From August 2027 Google requires apps to target Android 17 (API 37). Each autumn's new OS brings a small update issue.

## Going public later (N3)

Not planned yet. It adds store listings with screenshots, App Store review, and on Google Play a closed test with at least 12 testers for 14 days in a row before production. The N3 project lists what it will need.
