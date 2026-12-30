# Integrations

What each third-party service can and cannot do, as recorded during design on 25 and
26 December 2026. "Not checked" means exactly that. These facts change. **Re-check each one against the service's own
documentation in the phase that builds it**, and record the date.

Every integration follows the same rules:

- Connected by the owner on the service's own page. No agent signs up, pays or accepts terms
  (R-03).
- Its key or token goes into the secret vault and never comes back (R-19).
- Every number it returns is stored with the time it was fetched (R-17).
- Anything it sends, posts, spends or trades goes through the owner gate (R-04).
- It is built behind a capability trait, so the screen and the agents do not know the vendor.

## Models

| Service | What the design assumes | What was found | Risk |
| --- | --- | --- | --- |
| Language model providers, by key | Each agent has a model per kind of task, with a backup. Keys are added in Costs and access. | Standard. | Low. |
| A ChatGPT plan | The owner can use a ChatGPT Plus or Pro plan through "Sign in with ChatGPT". | OpenAI lets an approved app do this. Growth OS must be approved first, and the plan may only serve this app. | Medium: needs OpenAI's approval. Build key access first. |
| A Claude plan | Not offered. | Anthropic does not permit other products to sign in with a Claude plan. Claude models connect by a key. | None: the design already shows key only. |
| TypeSafe, Jev | A decision model that writes no text. It gets the prospects and the rules, one typed question (yes or no, a choice, or a score), and returns the answer with a probability. Runs in the EU for European data and in the US for US business. | This is the owner's description of the model. Its API was not checked. | High: a new kind of provider. Needs a spike before phase 4: the real API shape, regions, price, limits (Q17). |

### Mistral, by key

Read in [Mistral's documentation](https://docs.mistral.ai) on 30 December 2026. **Built from it and not tried with a real key**
until step 2.0.

- **Where it runs.** `https://api.eu.mistral.ai` works in data centers of the EU and of EFTA
  ([places](https://docs.mistral.ai/inference/regional-inference)). The usual address promises no place, so Growth OS never uses it.
  The account, its keys, the bills and the usage numbers may be kept elsewhere.
- **Trying a key.** `GET /v1/models` lists the models that this key may use at this address. It asks no model.
- **Asking.** `POST /v1/chat/completions`. The answer says how many tokens went in and out, and why it ended.
- **How much a model thinks.** What it thinks is paid for and takes room from its answer. Mistral Large 4 thinks as much as it can when it is
  told nothing ([reasoning](https://docs.mistral.ai/inference/conversations/reasoning)). So we say it: Small not at all, Large a little.
- **What it costs.** For a million tokens in and out, before the 10% for the EU address
  ([prices](https://docs.mistral.ai/inference/pricing)): Mistral Small 4 (`mistral-small-2603`) €0.1275 and €0.51, Mistral Large 4
  (`mistral-large-4-0`) €0.595 and €1.785. We store whole cents and round up, so a cost is never shown too low.
- **Which name.** Names that end in `latest` can become another model with another price, so we do not use them. We leave out models in
  "Labs" and "Public Preview", because they can change without a word and what they are sent cannot be kept out of
  training ([stages](https://docs.mistral.ai/inference/model-lifecycle)). After a model is retired its name can lead to the one that
  replaces it, at that one's price. The day is announced before. Neither of our two is being retired.
- **Limits.** A prompt and its answer may be 256,000 tokens long for Small and 1 million for Large. How many tokens a minute are served
  first depends on what the account spent in the last 30 days. More are served too, unless the model is busy. Then the answer is 429, as it always is over a fixed limit, and
  our router takes the backup or waits ([limits](https://docs.mistral.ai/inference/rate-limits)). The numbers for our two models are only in the account.
- **What a refusal means** ([errors](https://docs.mistral.ai/resources/error-glossary)): 401 is a wrong or expired key. 402 is money: no credit, a failed payment, or a
  limit that the owner set there. 403 is no permission. 429 is too many requests or no room. 5xx is their fault. Only the refusals that this page names
  count as free. After any other answer without a result we count the most that the call can cost (R-26).
- **What Mistral keeps.** Not keeping what was sent has to be asked for, and Mistral can refuse
  ([zero data retention](https://docs.mistral.ai/admin/monitor-comply/zero-data-retention)). Use for training is a setting of its own, and the API has
  another one than Vibe ([both](https://help.mistral.ai/en/articles/455207-can-i-opt-out-of-my-input-or-output-data-being-used-for-training)). Both
  belong to the owner. The dialogs for a key of Mistral ask the owner to turn off training with API data first. Nothing here can check that (R-20).

### OpenAI, by key

Read in [OpenAI's documentation](https://developers.openai.com/api/docs) on 30 December 2026. **Built from it and not tried with a
real key** until step 2.0.

- **Where it runs.** `https://api.openai.com` promises no place, so its models see no personal data and no memories (R-20). There is also an address for the
  EU, the EEA and Switzerland, `eu.api.openai.com`, for eligible organizations, at 10% more
  ([places](https://developers.openai.com/api/docs/guides/data-residency)). Growth OS does not use it yet.
- **Trying a key.** `GET /v1/models` lists the models that the key may use. It asks no model. It does not say whether the account has money.
- **Asking.** `POST /v1/chat/completions` ([reference](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)).
  Its answers have the shape of Mistral's, so both share `providers/chat.rs`.
- **What it costs.** For a million tokens in and out ([prices](https://developers.openai.com/api/docs/pricing)): GPT-6.2 Sol (`gpt-6.2-sol`) $2 and $10, GPT-6 Luna
  (`gpt-6-luna`) $0.10 and $0.50. The agents have limits in euros, and a model that is paid in another currency cannot be chosen. So a dollar counts as
  €0.95. The [European Central Bank](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html) had it at
  $1.0597 for a euro on that day, which is €0.9437 for a dollar. When a dollar costs more than €0.95, we count too little, and this number has to be changed in the program.
- **What could cost more, and is turned off.** Input that is written into their cache costs 25% more, so we ask for no
  writing ([caching](https://developers.openai.com/api/docs/guides/prompt-caching)). A faster service costs double, so we ask for the usual one. From
  272,000 tokens on a question costs double, so a longer one is not asked.
- **How much a model thinks.** Luna not at all, Sol a little, because it refuses not to think ([reasoning](https://developers.openai.com/api/docs/guides/reasoning)).
- **Which name.** GPT-6.3 Astra costs four times as much as Sol and is left out. Neither of our two is being
  retired ([list](https://developers.openai.com/api/docs/deprecations)).
- **What a refusal means** ([errors](https://developers.openai.com/api/docs/guides/error-codes)): 401 is a wrong key. 404 is no such model. 429 is too many requests, no
  credit or a limit in the account. These count as free. 400 and 403 can also come from a check of what was asked, and nobody says that this is free. So we count
  the most that the call can cost, as after any other answer without a result (R-26). OpenAI asks not to send the same again, so the backup is asked, and otherwise the task ends.
- **What OpenAI keeps.** It does not train with what comes through its API unless the owner allows it. It keeps it for up to 30 days to find
  abuse, and longer when the law or a case of abuse needs it ([data](https://developers.openai.com/api/docs/guides/your-data)). We ask it to keep no answer for later.

### Claude models of Anthropic, by key

Read in [Anthropic's documentation](https://platform.claude.com/docs) on 30 December 2026. **Built from it and not tried with a real
key** until step 2.0. Anthropic has a package for Rust. We do not use it, because every call goes through our own guarded way out, and it would be one more dependency.

- **Where it runs.** Anywhere, or only in the USA ([places](https://platform.claude.com/docs/en/build-with-claude/data-residency)). There is no place in the
  EU to choose, so its models see no personal data and no memories (R-20). We ask for "anywhere", because the USA costs 10% more.
- **Trying a key.** `GET /v1/models`. It asks no model. A key for the whole organization is refused with 400, because it needs the name of a workspace
  with every question ([keys](https://platform.claude.com/docs/en/manage-claude/api-keys)). The dialog asks for a key of one workspace.
- **Asking.** `POST /v1/messages`, version `2026-10-21`. The instructions stand beside the messages, and the answer comes in parts. JSON can only be asked for with
  a description of it, which our router does not have. So the instructions ask for it, and our router takes off marks for code around the whole answer.
- **What it costs.** For a million tokens in and out ([prices](https://platform.claude.com/docs/en/about-claude/pricing)): Claude Opus 5.6 $4 and $20, Claude Sonnet 5.6 $2
  and $10, Claude Haiku 5.5 $0.10 and $0.50. A dollar counts as €0.95, as with OpenAI. Above 100,000 tokens Haiku costs five times as much, so it is not asked
  such a question. The faster service is not used.
- **How much a model thinks.** Opus and Sonnet always think, and we ask for a little. Haiku does not think. What a model thinks is paid for.
- **What a refusal means** ([errors](https://platform.claude.com/docs/en/api/errors)): 400 is a wrong request or a limit that the owner set there. 401 is a wrong key. 402 is
  money. 403 is no permission. 404 is no such model. 413 is too long. 429 is too many requests. These count as free. When a model or a check refuses what was asked, that comes as an
  answer with its tokens, and those count. After 500, 504 and 529 we count the most that the call can cost (R-26).
- **What Anthropic keeps.** Up to 30 days, and up to 2 years what its checks for misuse flagged. It does not train with it without the owner's permission
  ([data](https://platform.claude.com/docs/en/manage-claude/api-and-data-retention)).
- **Which name.** None of the three is retired before October 2027 ([list](https://platform.claude.com/docs/en/about-claude/model-deprecations)).

### DeepSeek, by key

Read in [DeepSeek's documentation](https://api-docs.deepseek.com) on 30 December 2026. **Built from it and not tried with a real key** until step 2.0.

- **Where it runs.** `https://api.deepseek.com`. The company is in China and stores data there, so its models see no personal data and no memories (R-20).
- **What DeepSeek does with data.** Its [privacy policy](https://cdn.deepseek.com/policies/en-US/deepseek-privacy-policy.html) lets it train its models with what it collects.
  The [terms of use](https://cdn.deepseek.com/policies/en-US/deepseek-terms-of-use.html), 4.3, have a switch against it in the account, "Improve the model for everyone". Nothing says whether it holds for
  the API too. So the dialog says that DeepSeek may train with the data, and asks the owner to turn the switch off first. Plans and ideas of a business are no personal data, so they can go there when the owner chooses
  such a model.
- **Trying a key and asking.** `GET /models` and `POST /chat/completions`, without a version in the address
  ([reference](https://api-docs.deepseek.com/api/create-chat-completion)). Its answers have the shape of OpenAI's.
- **What it costs.** For a million tokens in and out ([prices](https://api-docs.deepseek.com/quick_start/pricing)): DeepSeek V4 Pro (`deepseek-v4-pro`) $1.32 and $3.96, DeepSeek
  V4.1 Flash (`deepseek-flash`) $0.30 and $1.20. That is at its peak hours, 01:00 to 04:00 and 06:00 to 10:00 UTC from Monday to Friday. At all other hours it takes half. We always count the higher price,
  so a cost is shown too high and never too low. A dollar counts as €0.95, as with OpenAI.
- **Which name.** `deepseek-flash` always leads to the newest small model, and DeepSeek gives no other name for it. Its price can change with it.
- **How much a model thinks.** Flash not at all, Pro a little. Told nothing, both think a lot.
- **What a refusal means** ([errors](https://api-docs.deepseek.com/quick_start/error_codes)): 401 is a wrong key, 402 no money, 422 a wrong value, 429 too many requests. These count as
  free. 400 also comes from its [check of what was asked](https://api-docs.deepseek.com/guides/safety), which is paid for and would say the same again. So we count the most that the call can cost, ask the backup,
  and never send the same again. After any other we count the most that the call can cost (R-26). An answer that was interrupted counts the same, and one that a filter took away counts as a refusal.

### Gemini models of Google, by key

Read in [Google's documentation](https://ai.google.dev/gemini-api/docs) on 30 December 2026. **Built from it and not tried with a real key** until step 2.0.

- **Where it runs.** `https://generativelanguage.googleapis.com/v1beta`. The [terms](https://ai.google.dev/gemini-api/terms) let Google store what is sent in any country where it has facilities. So its
  models see no personal data and no memories (R-20). The frame has it in the EU, and that is not what we found.
- **What Google does with data.** It does not train with what comes through a paid account. For the EEA, Switzerland and the United Kingdom the same holds without payment. It keeps questions and answers
  for 55 days to find misuse ([policy](https://ai.google.dev/gemini-api/docs/usage-policies)). Growth OS asks it to store nothing else, or they would also stand in the account for 55 days.
- **Trying a key.** `GET /models`. A wrong key can be told as a wrong request (400), because the question is always the same. With `FAILED_PRECONDITION` the account
  cannot pay.
- **Asking.** `POST /interactions` ([reference](https://ai.google.dev/api/interactions-api)). Google recommends it for new programs in place of `generateContent`.
- **What it costs.** For a million tokens in and out ([prices](https://ai.google.dev/gemini-api/docs/pricing)): Gemini Carbon (`gemini-4-carbon`) $4 and $20, Gemini Helium (`gemini-helium`) $1.50 and
  $7.50, Gemini 3.5 Flash-Lite (`gemini-3.5-flash-lite`) $0.30 and $2.50. A dollar counts as €0.95, as with OpenAI. An account in the euro zone is billed in
  euros, at the rate of Google for that month ([currencies](https://docs.cloud.google.com/billing/docs/resources/currency)).
- **What would cost more, and is turned off.** From 12 January 2027 on, Carbon and Helium take 25% more for what they write into their cache, and they write by
  themselves ([caching](https://ai.google.dev/gemini-api/docs/caching)). So we ask them not to. We also ask for the usual service, because a faster one costs more.
- **How much a model thinks.** Carbon a little, the others as little as they can. What it thinks costs the same as its answer and stands in a number of its own, so we add
  both. Together they stay inside the longest answer that we allow ([thinking](https://ai.google.dev/gemini-api/docs/thinking)).
- **What a refusal means** ([errors](https://ai.google.dev/gemini-api/docs/api-errors)): 401 is a wrong key, 402 no money, 403 no permission, 404 no such model, 429 too many requests, 5xx their
  fault. Google takes nothing for any of them ([billing](https://ai.google.dev/gemini-api/docs/billing)). 400 can also come from a check of what was asked, and a "failed" answer from a check
  of what was answered, which can cost. We count the most that these two can cost, ask the backup, and never send the same again (R-26).

## Growth

| Service | What the design assumes | What was found | Risk |
| --- | --- | --- | --- |
| Instantly | Cold outreach sequences the owner approved are created and sent. Replies come back. | Connects by key. The owner has the Growth plan and has used its API in another project. The API itself was not checked here. | Low. |
| Google Ads | Campaigns, budgets and results. A limit per account. | Connects by the owner's sign-in. API access needs a developer token that Google approves. | Medium: apply for the token early. |
| Meta, LinkedIn, X, TikTok ads | Listed as accounts, connected later. | Not checked in detail. | Check in phase 7. |
| ChatGPT ads | A €50 test, paid per click. | A self-serve Ads Manager exists, with bidding per click, open to European advertisers since 31 August 2026. The owner signs up there himself. | Low. No API is assumed: results may be typed in or read later. |
| Muse | Drafts social content and reads Facebook and Instagram numbers. | Connects by sign-in on Meta's page. It drafts and reads Meta numbers, and needs a network's own connection to post elsewhere. | High: posting to each network needs that network's own connection. The design shows drafts per network with an approval, which still holds. |
| Grok | Drafts posts and reply suggestions for X. | Connects by sign-in with the X account. It can draft and read X. X does not allow programmatic replies on self-serve access. | High for replies: the design already opens X with the text ready, and the owner sends it. |
| YouTube | A channel per business: upload after approval, results. | Not checked in detail. | Check in phase 7. |
| Higgsfield | Video generation. The owner plans to use it for Seedance 2.5. | The design's form takes a key ID and a key, write-only. Which models one key opens and how cost is reported were not checked. | Medium: cost per video must be read back for the video cost line. |
| Reddit | Reads public threads and each community's rules. The owner makes the profile and posts. | Each community has its own rules on self-promotion. Reddit's API terms were not checked. | Medium: read the API terms in phase 7. |
| Trustpilot | Invitations to all customers, replies to reviews. | The review rule the design follows: invite every customer or none, nothing offered in return. Its API was not checked. | Medium: check in phase 7. |
| Product Hunt | A launch the owner posts himself. | Scheduled up to 30 days ahead, live for one day from 12:01 Pacific time, posted from a personal account. Asking for votes is against its rules. | Low: no API is assumed. |
| Medium | Articles, after the business's own site. | Medium issues no new integration tokens. The design opens Medium's import page, the copy carries a link back to the original, and the owner publishes. | None. |
| Search data | What buyers type and where the site ranks. | Google's search data connects by sign-in. | Low. |
| AI answer checks | Twenty buyer questions asked in four chat tools each month. | Done by asking the tools, not signed in, three times each. Results vary from day to day and are a sample. | Medium: each tool's terms on automated questions must be read first. |
| Netvisor Marketplace | A listing sent for review. | A marketplace of partner integrations. The partner is responsible for the connection. | Low: the listing is sent by hand. |
| Procountor | A listing after a connection is built. | The partner program needs API certification, and the integration must be in use with at least two customers. | Medium: weeks of lead time. |
| Capterra | One free listing. | A basic listing is free and also appears on GetApp and Software Advice. | Low. |

## Money

| Service | What the design assumes | What was found | Risk |
| --- | --- | --- | --- |
| Stripe | Read payments, failed payments and retries. Growth OS never sees a card number. | Standard. Webhooks must be verified and handled once. | Low. |
| Alpaca | Paper trading first, then real money behind three locks. | The owner already uses Alpaca with his trading desk. | High for real money: see `docs/quality/security.md` and phase 6. |
| Price data | Health of the data feed is shown. A sign-in can expire. | Not chosen. | Choose in phase 6. |

## Not chosen yet

- The mail service for sending and reading business mail (Q7). Compared in F35.
- Where the product is hosted (Q4).
- Voice and video for calls (phase 8).
- What builds the software of a new business (phase 5).
