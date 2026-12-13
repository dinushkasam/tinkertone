# Privacy

The app sends no cookie, account, machine ID or song data. It talks to this site in two ways, and like any website, the site's host, Cloudflare, sees the IP address each request comes from.

## The update check

At launch, at most once a day, the app reads `https://tinkertone.moonlitmedow.com/latest.json` to see whether a newer version is out (versions up to 0.2.0-beta.1, called Audio Synth then, read `https://audio-synth.pages.dev/latest.json`, which is this site too). The request carries the app's name and version (`tinkertone/0.2.0`, say), and no cookie, ID or song data. Cloudflare sees your IP address, as with any web request; the site keeps nothing from it. You can switch the check off in Settings.

## Feedback and crash reports

The app sends a report only when you say so:

- **Feedback:** what you write, the app's version and your operating system. If you give an email address, it goes too, so we can answer you.
- **A crash report:** the app's version, your operating system, the error's message and its backtrace, which says where in the code it happened. In its file paths, your home folder becomes `~`, and a folder named just as your user name becomes `<user>`. Your name inside a longer folder name, such as `/tmp/alice-project/`, stays as it is. The next launch shows the report and asks before sending it. Saying Send also switches on Send crash reports in Settings, so later reports go without asking; switching it off makes the app ask again.

The app adds only its version and your operating system. It adds no song and no file of yours. Your message, and a crash's message and backtrace, are kept as they were sent.

**What reports are for:** we read feedback to answer you and to improve the app, and a crash report to find and fix the bug behind it. Reports are used for nothing else.

A report that can't be sent yet (you're offline, say) waits on your computer, in the app's data folder, and goes at the next launch. The app keeps at most 20 of each kind there, deleting the oldest.

**Where reports are kept:** the app sends each report over HTTPS, so it is encrypted on its way. Every report, with its email address and backtrace if it has them, is kept in a database at Cloudflare (D1). It is also copied into an issue in a private GitHub repository. Only the app's developers can read them. Nothing deletes them by itself: a report stays until someone deletes it by hand.

**Who else has them:** Cloudflare, which hosts this site and the reports' database, and GitHub, which holds the private copy. Nobody else gets them, and nothing is sold.

**Seeing or deleting a report you sent:** reports carry no account or ID, so write to [dinushkasam@gmail.com](mailto:dinushkasam@gmail.com), saying roughly when you sent it and what it said, or the email address you gave with it. We'll send you a copy, or delete it from both places.

To limit floods of reports, the site keeps the IP address each report came from, apart from the report. The first report that comes more than an hour later deletes it.

## The site

The site is hosted by Cloudflare Pages. It sets no cookies and runs no analytics.
