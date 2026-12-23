# Finds you jobs: referral asks on LinkedIn

This file holds section [6][s6] of the design. Read [the hub][hub] first: it holds the labels, the decisions, the open areas and the terms. The section numbers are the same in every file.

## 6. Referral asks on LinkedIn

**The need ([N5][n5]).** For each job, the app finds people at the company and asks some of them for a referral, inside the limits of 1 LinkedIn account. A referral is a person's own recommendation. The app asks, and only the person gives.

### 6.1 What 1 account allows

A free account gets 3 invite notes a month. It can invite 3rd-degree members from their profile, and members beyond 3rd degree only by InMail. The limits below come from LinkedIn's own help pages, and the table shows the lab's readings beside them. "Free" is LinkedIn's Basic account.

| Action | Free | Premium Career | Sales Navigator Core | Source |
|---|---|---|---|---|
| Connection requests a week | No number published. About 100 reported | Same | 150 to 250 claimed | [[30]][r30] says every plan has limits. The 100 is Fact (vendor) and Fact (user report) [[E9]][ev9-4.4] |
| Requests with a note | 3 a month, 200 characters. LinkedIn's other page says 5 for Basic and free members [[30]][r30] | Unlimited | Not stated | [[29]][r29]. The lab read "3 personalized invitations remaining for this month" on the test account ([section 15.5][s15.5]) |
| Too many pending requests | "Wait for up to one month" | Same | Same | [[31]][r31]. Users name 700 to 750 pending |
| Re-invite after a withdraw | Blocked "for up to three weeks" | Same | Same | [[31]][r31], and the lab's withdraw dialog |
| InMail credits a month | 0 | 5 | 50 | [[32]][r32], and free members "must upgrade" [[35]][r35] |
| Messages to Open Profile members | "A limited number" | No limit stated | No limit stated | [[33]][r33] |
| People searches and profile views | A monthly limit, number not shown | Same | Raised | [[34]][r34]. Users estimate 250 to 350 a month |
| Searches that don't count | Name searches in the top box, browsing 1st-degree connections, job searches | Same | Same | [[34]][r34] |
| Connecting out of network | No Connect button. InMail reaches members outside the network | InMail | InMail | [[35]][r35]. LinkedIn's page says "out of network" and names no degree. All 5 profiles offered Connect, 4 of them in the "..." menu, and the 5th asked for the member's email [[E28]][ev28] |
| An invitation restriction | "Typically lasts one week" [[30]][r30]. "Repeated suspensions may result in permanent restriction", for suspensions over automated activity [[31]][r31] | Same | Same | [[30]][r30] [[31]][r31] |

LinkedIn restricts accounts whose invitations are "ignored, left pending, or marked as spam" [[31]][r31]. It publishes nothing on account age.

**The arithmetic for 1 free account a month (Estimate).** A free account sends 215 to 430 connection requests (50 to 100 a week), and 3 of them carry a note. 45 to 215 get accepted (21% to 50%), and 12 to 25 get replies (5.8% of requests in 1 user's run [[E9]][ev9-15.4]).

A candidate's goal of 300 jobs at 10 asks each is 3,000 asks a month, 7 to 14 times what 1 account sends. So the weekly budget runs out, and how to spend it is Open. These are the options, and none is measured:

- **The best-scored jobs first.** The 3 monthly notes already go this way, by Decision ([below](#the-notes)).
- **The newest jobs first,** while a referral can still reach the recruiter before the shortlist.
- **An even spread,** a few asks for every job the candidate applies to.
- **The candidate's own picks,** with the rest by 1 of the above.

**Lean.** The best-scored jobs first 50%, the newest first 20%, an even spread 15%, the candidate's picks 15%.

The channels that need no invite add asks beyond the budget: messages to 1st-degree connections at the company, and to Open Profile members.

<a id="the-notes"></a>**The notes (Decision, maintainer).** The monthly notes go to the best-scored asks. A free account gets 3 notes a month today. If LinkedIn changes that limit, the app uses the account's current limit (maintainer, 2026-11-18). Every other ask is a bare invite, then a message after the accept.

**The nearest degree first (Decision, maintainer, 2026-11-18).** Among people at the company, the app asks the nearest degree of connection first: a 1st-degree connection before a 2nd, and a 2nd before a 3rd. A 1st-degree connection takes a message with no invite, so it also spends none of the weekly budget.

### 6.2 The referral and posts flows

The maintainer's 2 flows depend on 2 beliefs. The first is that the People search page gives the app enough to pick people with no profile opened. The second is that the way the app opens a profile matters to LinkedIn. [X15][x15] to [X20][x20] tested both, read-only [[E9]][ev9-10].

**The referral flow.** The app opens LinkedIn's People search for the company in a browser tab and keeps the tab open. It reads the result cards and shows them in the app, with no profile opened. The candidate, or autopilot, picks people. For each pick, the app clicks the card in the open tab, and the app sends the ask from the profile or from the card itself.

**The posts flow.** At the candidate's scan interval, every day by default, the app runs a posts search such as "hiring software engineer bangalore", sorted by date, and keeps the tab open. A post's author is a person who wants to hire, and the app sends that person the same asks.

What the lab found (Fact (lab), [X15][x15] to [X20][x20] [[E9]][ev9-10] [[E20]][ev20]):

- **The People search page holds every card's name, profile link, degree, headline, city and Connect link** ([X17][x17]). On the first page, 10 of 10 cards had a name and link, and 8 of 8 Connect links opened the invite form on the search page itself.
- **A click inside LinkedIn creates search attribution, and a stored link opened later doesn't** ([X15][x15], [X17b][x17b]). Search attribution is LinkedIn's record that a profile view came from a click on 1 of its search pages. It has 3 parts, all made at the click: the `Referer` header, LinkedIn's `x-li-page-instance` header naming the search page, and an `updateSearchHistoryRequest` the search page posts with the clicked member's ID. A Cmd-click from a tab left open 60 minutes still carried it, and so did a Chrome restart that restored the tab ([X17c][x17c]).
- **A name search from the top box also creates search attribution** ([X16][x16], [X16r][x16r]), and LinkedIn's help says a name search doesn't count toward the monthly limit [[34]][r34]. So the app can reach a person again when the search tab is gone.
- **A program can produce the same 3 parts.** Opening the profile with `window.open` and CDP's user activation matched a real Cmd-click on every measured field. Opening it with CDP's `Page.navigate` sent `Sec-Fetch-Site: none` beside a `Referer`, a pair no click makes ([X22][x22] [[E19]][ev19]). Whether any LinkedIn model compares the parts is Unknown.
- **The posts search page lists each author with a link, and no link to the post** ([X18][x18]). The app can get the post's link in 3 ways. The "Copy link to post" menu gives it, but the menu records a share and puts the copier's ID in the link. LinkedIn's own events for each post shown also carry the link, and so does a click on the post ([X18b][x18b] [[E20]][ev20]).

### 6.3 Ways to find people

| Way | What it is | Measured | Open |
|---|---|---|---|
| P1. LinkedIn's People search | Signed in, the app reads the cards with no profile opened | 10 of 10 cards with name, link and degree ([X17][x17]) | Counts toward a monthly limit LinkedIn doesn't publish |
| P2. A name search from LinkedIn's top box | Signed in, 1 name at a time | Creates search attribution ([X16][x16]). Doesn't count toward the limit [[34]][r34] | Whether the right person comes first |
| P3. The posts search | People who posted "hiring" | Each post's author with a link ([X18][x18]) | How many posts name a referral path |
| P4. A search engine, then P2 | Google's results give name, title, company and city | 12 to 13 people per company. 0 to 4 of them in P1's list. Bing challenged 2 of 3 queries and DuckDuckGo refused all ([X28][x28] [[E16]][ev16]) | Google at volume |
| P5. An extension's content script | Reads P1's page in the candidate's own Chrome | 12 links and 9 Connect buttons read ([X21b][x21b] [[E12]][ev12]) | Nothing sent through it |

P1 and P4 found mostly different people, so P4 adds people as well as saving search budget.

**Lean.** As the main way, P1 40%, P4 25%, P2 15%, P3 10%, P5 10%.

### 6.4 Ways to send the ask

Every send is irreversible, so the app settles each send by reading LinkedIn's Sent list.

| Way | What it is | Measured | Open |
|---|---|---|---|
| S1. A CDP click on Connect | [AR1][ar1], human-shaped input | 3 invites sent, each settled by reading and withdrawn: 1 from a search card, 1 with a 56-character note, 1 with the driver killed 300 ms after the click [[E18]][ev18] [[E28]][ev28] | None |
| S2. The same from the profile, after a plain click on the member's name | Attribution with no new tab ([X15][x15], [X25d][x25d]) | 1 invite sent through the profile's "..." menu, settled and withdrawn [[E28]][ev28] | None |
| S3. OS input into a background Chrome | [AR7][ar7] | 10 of 10 clicks arrived on a fixture page ([X4p][x4p]). The 1 LinkedIn try reached a member who requires their email, so nothing was sent [[E28]][ev28] | 1 invite to a member with no email gate |
| S4. Untrusted clicks from a content script | [AR5][ar5] | 1 invite sent, settled and withdrawn. LinkedIn accepted clicks whose events all had `isTrusted` false, so S4 overturns [AS14][as14] for 1 invite [[E28]][ev28] | Whether LinkedIn treats such invites differently later |
| S5. A message to a 1st-degree connection | Needs no invite | [X37][ev-x37]: 1 referral ask reached a member who had accepted, and 3 were lost to a second chat box | Replies over weeks |

**Lean.** S1 35%, S2 30%, S3 15%, S5 15%, S4 5%.

What the sends changed (Fact (lab) [[E28]][ev28]):

- **The click alone completes a send ([AS13][as13] overturned).** With the driver and Chrome killed 300 ms after the click, the invite still reached the Sent list. So a send stays `Sending` until a read of the Sent list settles it, and the app never clicks again after a crash.
- **Some members accept invites only from people who know their email ([AS16][as16] narrowed).** The form says "To verify this member knows you, please enter their email to connect" and disables "Send without a note". 1 of 5 members did this. The app reads the form before the send, records the gate, and moves on.
- **The profile is the main route ([AS12][as12] narrowed).** 0 of 5 members, all 3rd-degree or further, offered Connect on a search card. 4 of 5 profiles hid Connect in the "..." menu.
- **A loose match can invite the wrong person.** The profile's side list offers Connect for other members, and LinkedIn keeps a hidden copy of the profile's buttons in a sticky header. The app's send matches only LinkedIn's label "Invite NAME to connect", or an item in the menu just opened, and only an element drawn at its own centre.

**Invites kept, and the ask after the accept (X37, Fact (lab), 2026-11-03 and 2026-11-04).** [X37][ev-x37] sent 10 invites with no note from the test account, 1 to a member at each employer [X36][ev-x36] had applied to, 6 to 15 minutes apart, and withdrew none. Each invite was confirmed on LinkedIn's Sent page:

| Measure | Result |
|---|---|
| Accepted within 21 hours | 4 of 10 |
| Referral asks that reached the member's thread | 1 of 4 |
| Asks that did not go out | 3, to the members at Everpure, InMobi and BitGo. Each was typed into a second chat box, beside the window left open from the first send, and its Send click didn't send it |
| Restrictions, limit messages or sign-outs | 0 |

The runner writes an intent row before each ask and skips any member who has one, so no ask went twice, and the 3 lost asks wait for the maintainer ([Q-X37-RESEND][q-x37-resend]). 2 more faults showed. The Everpure ask opens "Hi G," because the runner took the first word of "G Arun Kumar" as the first name. So a message step closes every open chat window before it opens a composer, confirms the send by reading the thread, and never splits a LinkedIn name on its first space. S5 in the table above, a message to a 1st-degree connection, is the step X37's ask used.

### 6.5 What the app stores

No failure may leave the app broken. So every result, pick and send is a database row, and each ask moves through 1 set of states (Decision, maintainer). Each state has 1 way to resume after a crash:

| State | Written when | After a crash, the app |
|---|---|---|
| Listed | The app reads the result from the search page | Shows it |
| Picked | The candidate or autopilot picks the person | Reaches the person again: a click in the open tab, or a name search |
| Sending | Before the Connect click, the point of no return | Reads LinkedIn's Sent list. Found: Sent. Not found: stays Sending and reads again after 10 minutes, up to 3 reads, then `unconfirmed`. The app never clicks Connect again for this person |
| Sent | The app reads the invite back on the page | Waits for the accept |
| Accepted, Messaged, Replied | The app reads each on LinkedIn | Continues from that state |

The app doesn't store search attribution, because it exists only at the click. The rows store what the app needs to make the click again.

**The closest public case (Fact (user report), r/GTMbuilders, August 2026 [[E9]][ev9-4.4]).** 1 user drove their own LinkedIn session from their own machine with a Playwright script: 601 requests in 3 weeks, 299 accepted (49.8%), 35 replies, no ban. They stopped after 3 problems.

They sent 1 request twice, because they wrote "sent" only after the send. Their rhythm was one no person produces: exactly 40 a day, exactly 30 minutes apart. They also hit 1 verification wall.

Their own fix was "write 'sending' before you act and confirm after", which is the Sending state above.

### 6.6 The message, and the people who receive it

**The message (Fact [[E9]][ev9-12.1]).** The maintainer's template is "Hi {x}, I would like to get a referral for the role of {y} at {z}. I have relevant experience in {a} at {b}." It has 93 fixed characters, and 180 to 222 characters once filled. A free account's note holds 200 characters ([section 6.1][s6.1]), so a filled note over 200 is shortened at {a} before it is sent, and a message after the accept has no such limit. No field needs another member's profile.

If an LLM picks {a}, the app fills {x} after the LLM returns, so the LLM sees no other member's data. Each ask draws its opener from a pool of similar openers, so no 1 sentence repeats across thousands of senders (Decision, maintainer).

**Many installs asking the same people.** Recipients already notice the repeats. A reply with 63 votes reads: "now it happens so often I dont even open the messages" (Fact (user report) [[E9]][ev9-16]). 5 fixes exist, listed simplest first, and which of them ship is still open:

1. Prefer people with a real tie to the candidate: a shared school, employer or connection.
2. Draw at random among the eligible people.
3. Draw each opener from a pool.
4. Cap asks per company per week, and never ask 1 person twice.
5. Keep a shared registry of who was asked. It needs a server, so it is out of v0.1.

**Lean.** Fixes 1 to 4 all ship in v0.1 70%, a subset of them 30%.

**The receiver's reaction is an account signal.** LinkedIn restricts accounts whose invitations are "ignored, left pending, or marked as spam" ([section 6.1][s6.1]). So a repeated or cold ask costs the candidate as well as the person who receives it. Fixes 1 to 4 also protect the candidate's account.

**Who is eligible (Requirement).** No degree limits who the app asks: 1st, 2nd and 3rd-degree members are all eligible. Open Profile members take no invite.

**Who is asked first (Open).** No order is measured, because no reply rate exists per order yet. These are the options:

| Option | The order | For it |
|---|---|---|
| By tie, then by role | 1st-degree connections at the company, then people who share a school, a past employer or a connection, then 2nd and 3rd-degree members in [R12.16][R12.16]'s role order: hiring manager, peer, recruiter, leadership | A 1st-degree message spends no weekly budget ([S5][way-s5]). A tie gives the note a true reason. It is fix 1 above |
| At random among the eligible | Any eligible person | Spreads asks across installs, which is fix 2 above |
| By role only | Hiring manager, peer, recruiter, leadership | The person who decides is asked first |
| The candidate picks | The cards from the search, in the app | The candidate knows who they know |

[Spec 12][R12.16] was drafted with the first order.

**Lean.** By tie then role 55%, the candidate picks 20%, by role only 15%, at random 10%. Channels outside LinkedIn, such as an email to an employee, are out of spec 12 today, and no version rules them out.

### 6.7 Who clicks

Each LinkedIn feature runs in 1 of 2 ways, and the risk differs:

| Feature | The candidate clicks | Autopilot |
|---|---|---|
| Find people for a job | Yes, 1 search per click | The outreach schedule runs it ([spec 12 R12.16][R12.16]) |
| Pick a person and send the ask | No. v0.1.0 has no Send button on a draft, and the maintainer removed manual sends on 2026-12-14 | Only with invite or message autopilot on ([R12.17][R12.17]) |
| Contact sync: who accepted, who replied | On the candidate's click | Every 6 hours with outreach autopilot on ([R12.14][R12.14]) |
| Signed-out job search | A scan the candidate starts | Scheduled scans |

LinkedIn's User Agreement section 8.2 names "bots or other unauthorized automated methods to ... send or redirect messages". The candidate chooses per feature, and the risk notice says what each switch risks ([R12.3][R12.3]).

<!-- link targets -->
[s6]: #6-referral-asks-on-linkedin
[hub]: README.md
[n5]: README.md#n5
[r30]: https://www.linkedin.com/help/linkedin/answer/a550555
[ev9-4.4]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#44-behaviour-caps-warm-up-hours
[r29]: https://www.linkedin.com/help/linkedin/answer/46662
[s15.5]: evidence.md#155-q-connect-test-and-the-5-invites
[r31]: https://www.linkedin.com/help/linkedin/answer/a551012/types-of-restrictions-for-sending-invitations
[r32]: https://www.linkedin.com/help/linkedin/answer/a541643
[r35]: https://www.linkedin.com/help/linkedin/answer/a548094
[r33]: https://www.linkedin.com/help/linkedin/answer/a541684/manage-your-open-profile-settings
[r34]: https://www.linkedin.com/help/learning/answer/a564226
[ev28]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/invites-send-paths.md
[ev9-15.4]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#154-the-arithmetic-for-1-free-account-a-month-estimate
[x15]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#101-x15-what-linkedin-learns-about-how-a-member-reached-a-page
[x20]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#106-x20-does-google-list-linkedin-job-pages-today
[ev9-10]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#10-the-experiments-x15-to-x20
[ev20]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x18-posts-and-post-links.md
[x17]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#103-x17-the-maintainers-referral-flow
[x17b]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#103-x17-the-maintainers-referral-flow
[x17c]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x17-long-waits.md
[x16]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#102-x16-a-name-search-from-linkedins-top-search-box
[x16r]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x16r-name-search.md
[x22]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x22-program-made-attribution.md
[ev19]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x22-program-made-attribution.md
[x18]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#104-x18-posts-search-and-a-click-on-a-posts-author
[x18b]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x18-posts-and-post-links.md
[x28]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x28-people-search-engines.md
[ev16]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x28-people-search-engines.md
[x21b]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21b-content-script.md
[ev12]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21b-content-script.md
[ar1]: browser-and-safety.md#ar1
[ev18]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/connect-test-and-withdraw.md
[x25d]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x25d-same-tab.md
[ar7]: browser-and-safety.md#ar7
[x4p]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/ar7-primer.json
[ar5]: browser-and-safety.md#ar5
[as14]: evidence.md#as14
[as13]: evidence.md#as13
[as16]: evidence.md#as16
[as12]: evidence.md#as12
[ev9-12.1]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#121-what-the-llm-gets
[s6.1]: #61-what-1-account-allows
[ev9-16]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#16-many-users-asking-the-same-people
[way-s5]: #64-ways-to-send-the-ask
[R12.16]: ../../specs/12-linkedin-plugin.md#r12-16
[R12.17]: ../../specs/12-linkedin-plugin.md#r12-17
[R12.14]: ../../specs/12-linkedin-plugin.md#r12-14
[R12.3]: ../../specs/12-linkedin-plugin.md#r12-3
[ev-x37]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x37-invites-kept-and-the-referral-ask
[ev-x36]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x36-the-unattended-batch-on-greenhouse
[q-x37-resend]: README.md#21-open-questions
