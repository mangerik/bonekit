# The protocol between Bonekit and an AI gateway

**English** · [Bahasa Indonesia](id/ai-protocol.md)

Version 1. The server of [Bonekit AI](guide.md#bonekit-ai) speaks it, and so does a fake gateway for tests.

Bonekit works with the agent that a person already has, without an account and without this protocol. This page is for another way: the agent runs on the person's computer, and its calls to a model go through a **gateway**, which passes them to the maker of the model and counts credits. Anybody may build a gateway or a client from this page.

```
 editor ──▶ agent ──▶ client on this computer ──HTTPS──▶ gateway ──▶ maker of the model
```

The editor and the program `bonekit` open no network. The client is a program of its own, and only it knows the token of the account. The same program looks for [new versions of the editor](guide.md#new-versions), without this protocol and without an account.

## Words

| Word | Meaning |
|---|---|
| Client | The program on the person's computer that speaks to the gateway |
| Account token | Belongs to one device of one account. From [signing in](#signing-in) |
| Run | One order to the agent, from the first call to a model to the last. Has a `run_id` that the client makes |
| Run token | Lets the agent's calls through, for one run only |
| Credit | What the gateway counts in. A whole number. What one is worth is the business of the gateway |
| Cap | The most that a run may cost. Set aside before the run begins |
| Closing part | The last part of a cap. The gateway keeps it for the last calls, so that the agent can close its work |
| Must, may | As usual in such documents: a rule, and a permission |

## In general

- **Address.** The client takes the address of the gateway from its settings. The paths below are added to it. The pages of the service, for example the one to buy credits, are settings too: the protocol does not carry them.
- **HTTPS.** The client must use it and check the certificate, except to an address on the same computer. It must not follow a redirect, because its token would go along.
- **Version.** It is in the path: `/v1/`. Within a version a gateway may add fields, kinds and errors, and a client must pass over what it does not know. Anything else is a new version. A gateway that does not speak a version answers `404`.
- **Form.** Requests and answers are JSON in UTF-8, except [signing in](#signing-in), which sends a form, and the [calls to a model](#calls-to-a-model). Times are texts like `2030-01-31T14:02:00Z`, in UTC. The seconds may have a fraction, as in `14:02:00.511Z`; the client reads both.
- **Tokens** go into the header `Authorization: Bearer <token>`, never into an address. A gateway takes the account token everywhere except for calls to a model, and there only the run token. An answer with a token says `Cache-Control: no-store`.

| Call | Token | For |
|---|---|---|
| `POST /v1/device/code` | none | Begin to sign in |
| `POST /v1/device/token` | none | Ask whether the person has said yes |
| `POST /v1/device/revoke` | account | Sign this device out |
| `GET /v1/account` | account | Credits, plan, the models on offer |
| `POST /v1/estimate` | account | What a run may cost |
| `POST /v1/runs` | account | Set credits aside and begin a run |
| `POST /v1/model/…` | run | A call to a model |
| `POST /v1/runs/{run_id}/finish` | account | End a run and pay for it |
| `GET /v1/runs` | account | The runs of this account and what they cost |

## Signing in

The device flow of [RFC 8628](https://www.rfc-editor.org/rfc/rfc8628). The client never sees a password.

**1.** `POST /v1/device/code`, as `application/x-www-form-urlencoded`:

| Field | |
|---|---|
| `client_id` | The name of the client program. It proves nothing |
| `device_label` | Optional, at most 100 characters. A longer one is a `bad_request`, and an empty one counts as none. What the person will see in the list of their devices. The client must show it before it is sent, because the name of a computer often contains the name of a person |

The answer has `device_code`, `user_code`, `verification_uri`, `expires_in` and `interval`, both in seconds, and may have `verification_uri_complete`. The usual values are 600 and 5.

**2.** The client shows `user_code` and opens `verification_uri` in the browser. It opens only an `https` address, or one on the same computer. There the person signs in, and says whether this code is on their screen.

**3.** Meanwhile the client asks every `interval` seconds: `POST /v1/device/token`, as a form, with `grant_type` = `urn:ietf:params:oauth:grant-type:device_code`, `device_code` and `client_id`. The answer is `{"access_token": "…", "token_type": "Bearer"}`, or an error with the status 400:

| `error` | The client |
|---|---|
| `authorization_pending` | goes on asking. With `max_devices`: see below |
| `slow_down` | goes on, with 5 seconds more between two questions from now on |
| `access_denied` | stops: the person said no |
| `expired_token` | stops, and offers a new code |
| `invalid_grant` | stops: the code is not known, or has already given its token |

**No room for another device.** An account can have a limit of devices. If the person says yes and there is no room, the page tells them, and the code stays as it was. As long as that is so, `authorization_pending` has one more field, `max_devices`, the number of devices that the account has room for:

```json
{ "error": "authorization_pending", "error_description": "A sentence in English for people.", "max_devices": 3 }
```

The client goes on asking, and can tell the person why nothing happens, and that a device can be removed on the page of their account. Once there is room the field is gone, and the person says yes to the same code again. The field also goes away when they say no. A client that does not know it goes on asking until the code is too old, as with every `authorization_pending`.

**The account token.**

- The client keeps it in the Keychain (macOS), the Credential Manager (Windows) or the Secret Service (Linux). Where there is none, it may use a file that only its owner can read, and must say so on the screen.
- It never goes to the agent, into a log, or into the folder of a character.
- A gateway keeps only a hash of it. It ends when the device signs itself out or the person does it on the page of their account (`session_revoked`), or after 90 days without use (`session_expired`). There is no second token to renew it with; the person signs in again.
- When it ends, the token of a run that this device has begun ends with it.

**Signing out:** `POST /v1/device/revoke` with the account token and no body. The answer is `{}`, and from then on this token gets `session_revoked`. Other devices stay signed in. It also works for an account that is paused and a service that is off. The client finishes its open run first, because it cannot do so afterwards; the gateway would settle it at its `expires_at`. Then it forgets the token, also when the gateway did not answer. In that case it says that the device can still be signed out on the page of the account.

## The calls

### `GET /v1/account`

```json
{
  "signed_in_as": "m…@example.com",
  "account_id": "3f0b8a52-7c1e-4d0a-9a53-1f6f0c2b7e44",
  "device_label": "Desk",
  "credits": {
    "available": 120,
    "held": 30,
    "lots": [
      { "kind": "plan", "credits": 50, "expires_at": "2030-01-31T00:00:00Z" },
      { "kind": "bought", "credits": 100, "expires_at": null }
    ]
  },
  "plan": { "name": "Example", "ends_at": "2030-01-31T00:00:00Z", "renews": false },
  "models": [
    {
      "id": "example-1",
      "name": "Example",
      "detail": "A model by Example Ltd",
      "api": "openai-chat",
      "data_goes_to": ["Example Ltd (country)"],
      "about_credits": { "new": 40, "change": 10 },
      "prices": { "input": 10000, "cache_write": 10000, "cache_read": 1000, "output": 500000 }
    }
  ]
}
```

| Field | |
|---|---|
| `signed_in_as` | For the screen only. The gateway shortens it |
| `account_id` | Optional. A string that is the same for the life of the account and different for every other one. It says nothing about the person: not the address, not a part of it, and not a number that counts accounts. With it a client knows the same person again after signing out, for what it keeps on their computer. Without it a client must take every sign-in for somebody else |
| `device_label` | As sent when signing in, or `null` without one |
| `credits.available` | What a new run can set aside. Never below zero |
| `credits.held` | Set aside for runs that are not settled |
| `credits.lots` | Where the credits come from, in the order in which they are used. Together they are `available` + `held`. `kind` is `plan`, `bought` or `given`. `expires_at` is `null` if the gateway names no end. Whether and when credits end is a rule of the service, not of this protocol |
| `plan` | `null` without one. `renews` is `false` if the person has to pay again by themselves |
| `models` | What is on offer at this moment. `id` goes back into the other calls, and says nothing by itself: it may stand for a model or for a level such as "better". `name` and the optional `detail` are for the screen |
| `api` | The form in which this model wants its [calls](#calls-to-a-model) |
| `data_goes_to` | Who gets the words and pictures of a run. The client must show it before the first run with this model |
| `about_credits` | About what a new character and a change cost |
| `prices` | Optional. Today's prices, in credits for a million tokens. For the screen only, may have a fraction. The client must not work out a charge from them |

### `POST /v1/estimate`

```json
{ "model": "example-1", "purpose": "new", "drawing_bytes": 0, "character_bytes": 0, "pictures": 1 }
```

`purpose` is `new` for a new character or `change`. The sizes are those of `drawing.svg` and `character.toml`; their content is not sent. The answer:

```json
{ "low_credits": 20, "high_credits": 60, "cap_credits": 80 }
```

An estimate promises nothing and sets nothing aside. `cap_credits` is the cap that the gateway proposes. The client shows all three before the person begins.

### `POST /v1/runs`

```json
{ "run_id": "5e0c1c36-6e0b-4d57-9d0f-7a4b8f0f6a11", "model": "example-1", "purpose": "new", "cap_credits": 80 }
```

`run_id` is a random UUID in small letters, version 4. **The client writes it down before it sends it**, until the run is finished. `cap_credits` is what the person agreed to, 1 or more. The gateway looks at the balance and sets the cap aside in one step, so runs that begin at the same moment cannot use the same credits. The answer:

```json
{ "run_id": "5e0c1c36-6e0b-4d57-9d0f-7a4b8f0f6a11", "run_token": "…", "expires_at": "2030-01-31T14:32:00Z", "cap_credits": 80 }
```

A run ends at `expires_at`, whether it was finished or not. The gateway decides how long that is, and the client goes by this field only. The agent gets neither token: the client gives it an address on this computer and a word of its own, and puts the run token in place of that word.

### Calls to a model

`POST /v1/model/` and then the path that the maker of the model has for it, with the run token:

| `api` | Path after `/v1/model/` | Form |
|---|---|---|
| `openai-chat` | `v1/chat/completions` | Chat Completions of OpenAI |
| `anthropic-messages` | `v1/messages` | Messages of Anthropic |
| `google-generate-content` | `v1beta/models/{model}:streamGenerateContent` | Gemini API of Google |

- The model named in the request is the `id` of the run. A run has one model.
- The client passes on the body as the agent wrote it. Of the headers it sends only `Content-Type`, `Accept` and those that begin with `anthropic-`, and its own `Authorization`.
- The gateway changes three things in a request: the name of the model, the limit of the output, so that it fits what is left of the cap, and the wish to have the numbers of tokens at the end. The answer is passed on as it comes, also while it is still being written.
- **What counts is what the maker reports** at the end of each answer, and what the maker takes for it. The gateway does not count words by itself.
- **If the client goes away**, the gateway listens to the maker to the end, because the numbers come last. If they never come, the call costs nothing.
- Each call is a new one. A call that is sent twice is counted twice.
- If the maker finds a mistake in the request itself (400, 413, 422), its answer is passed on. Any other failure of the maker, before it has begun to answer, is `model_unavailable`. A gateway never moves to another model by itself. A stream that breaks off has simply no end, as with the maker.
- Before each call the gateway looks at what is left of the cap. If it is not enough for the call, the answer is `cap_reached`.

**What is left of the cap.** With each answer of a model the gateway says two things, counted with this answer and all others that have ended:

| Name | |
|---|---|
| `Bonekit-Credits-Left` | What is left of the cap, a whole number, rounded down |
| `Bonekit-Closing` | `true` when only the closing part is left, otherwise `false` |

A stream has them at its very end, behind the last event of the maker, as two comments of [server-sent events](https://html.spec.whatwg.org/multipage/server-sent-events.html), which every reader of such a stream passes over. An answer in one piece has them as headers with the same names. A stream that broke off has neither.

```
data: [DONE]

: Bonekit-Credits-Left: 12
: Bonekit-Closing: true

```

Until it has said `true`, the gateway fits the output of a call so that the closing part stays whole. After it, the next calls may use all that is left, and bonekit.com lets each of them write up to 4,000 tokens. How many fit belongs to the gateway. So the client can let the agent close its work with one small edit, a check and its last words: what it has written stays, and `bonekit check` passes if possible. How large the closing part is belongs to the gateway, which has to count with a next request about as large as the last one. A request that is suddenly much larger can still meet `cap_reached`. The closing part lies inside the cap: no charge ever passes the cap, also not for these calls.

### `POST /v1/runs/{run_id}/finish`

```json
{ "result": "done", "check": true }
```

`result` is `done`, `stopped` (by the person) or `failed`. `check` says whether `bonekit check` passed at the end, or `null` if it was not asked. The answer:

```json
{ "run_id": "5e0c1c36-6e0b-4d57-9d0f-7a4b8f0f6a11", "result": "done", "charged_credits": 42, "credits": { "available": 78, "held": 0, "lots": [] } }
```

`credits` is as in `GET /v1/account`, and shows the balance of now. The gateway first waits for the calls of this run that are still being counted, so an answer may take as long as the maker does. From the moment it is asked, the run takes no new calls.

`charged_credits` is never more than the cap, whatever the maker reports. The rest of what was set aside is free again. Whether a run that failed costs something is a rule of the service: the client shows the number, and does not say "nothing was charged" before it has seen a zero.

**A run that nobody finishes** is settled by the gateway at `expires_at`, with what was counted until then. Asking to finish it afterwards gives the same answer as usual, with `result` = `null`.

### `GET /v1/runs`

The runs of this account, from all its devices, the newest first:

```json
{
  "runs": [
    {
      "run_id": "5e0c1c36-6e0b-4d57-9d0f-7a4b8f0f6a11",
      "started_at": "2030-01-31T14:02:00Z",
      "model": "example-1",
      "purpose": "new",
      "state": "done",
      "charged_credits": 42
    }
  ],
  "next": "…"
}
```

`state` is `running`, the `result` that `finish` was given, or `unfinished` for a run that the gateway settled by itself. `charged_credits` is `null` while it is running. `model` is the `id` that was chosen, also if it is not on offer any more. There are no words in this list, because the gateway has none.

A page has as many runs as the gateway likes. `next` is `null` on the last one; otherwise the client gets the next page with `GET /v1/runs?after=<next>`. What is in `next` is the business of the gateway. How far back the list goes is a rule of the service.

## The same `run_id` twice

An answer can get lost on the way, so the client sends the same request again, with the same `run_id`, until it has one. That never costs more.

| What comes again | The gateway |
|---|---|
| `POST /v1/runs`, the same content | gives the same run, with the same cap and end. Nothing is set aside a second time. The run token may be a new one; the client uses the one it got last |
| `POST /v1/runs`, another content, or the run of another account | `run_id_used` |
| `POST /v1/runs`, for a run that is over | `run_finished`. A new run needs a new `run_id` |
| `finish`, also with another `result` | gives the first `result` and the first `charged_credits`. A run is charged once |

A client that was closed in the middle finishes the run that it has written down as soon as it starts again. Until then its credits stay set aside. A client that finishes a run later sends the `result` that the run really had, and `failed` only for a run that broke off.

A refusal does not prove that a run has not begun: the answer to the first request can be lost, and only the second one be refused. After any refusal of `POST /v1/runs` the client therefore sends `finish` with `failed`, and forgets the run only when it has the result, or `unknown_run`.

## Errors

Every error that the gateway itself makes has a header `Bonekit-Error` with its name, and this body. In a call to a model, an error without that header comes from the maker.

```json
{ "error": "not_enough_credits", "error_description": "A sentence in English for people.", "needed": 80, "available": 12 }
```

The client goes by `error`. If it does not know it, it goes by the status. `error_description` never repeats anything from the request.

`service_limit_reached` came later than the others. A client that does not know it goes by the status 429, and so it waits for `Retry-After` as with `too_many_requests`. A limit of one account stays `too_many_requests`. A run that has begun goes on when the service reaches its limit, and asking again for it still works.

| `error` | Status | When | The client |
|---|---|---|---|
| `bad_request` | 400 | The request is not as this page says | has a mistake. Does not repeat it |
| `model_not_offered` | 400 | The model is not on the list, or a call names another one than the run | asks for the account again and lets the person choose |
| `invalid_token` | 401 | No token, an unknown one, or the wrong kind | asks to sign in |
| `session_expired` | 401 | The account token was not used for too long | asks to sign in |
| `session_revoked` | 401 | The device was signed out | asks to sign in |
| `not_enough_credits` | 402 | The cap is more than what is available. With `needed` and `available` | shows both numbers, and the person's own agent as the first way on |
| `cap_reached` | 402 | The rest of the cap is not enough for this call, the closing part included. With `cap_credits` | stops the agent and finishes the run. The files stay |
| `account_paused` | 403 | The account may begin nothing at the moment | says so |
| `not_found` | 404 | No such address | |
| `unknown_run` | 404 | This account has no such run | forgets the run |
| `run_finished` | 409 | The run is over: finished, or past `expires_at` | finishes it, to learn what it cost |
| `run_id_used` | 409 | See [above](#the-same-run_id-twice) | makes a new `run_id` |
| `too_many_runs` | 409 | The account has as many runs going on as it may | waits, or finishes the one it has written down |
| `request_too_large` | 413 | With `max_bytes` | tells the agent |
| `too_many_requests` | 429 | Too many requests, or a limit for a time was reached. With the header `Retry-After` in seconds | waits that long, and tells the person how long |
| `service_limit_reached` | 429 | `POST /v1/runs` only: the whole service has reached a limit of its own, such as the credits of a day for all accounts together. The person has done nothing too often. With the header `Retry-After` in seconds | waits that long, tells the person how long, and does not say that they asked too often |
| `internal` | 500 | A mistake in the gateway | tries again later |
| `model_unavailable` | 502 | The maker does not answer | offers to try again, or another model with its price. Never changes it by itself |
| `service_off` | 503 | The service is switched off | says so |

An account that is paused, or a service that is off, refuses `POST /v1/estimate`, new runs and calls to a model. `GET /v1/account`, `GET /v1/runs`, `finish` and signing out still work, and so does asking again for a run that has begun.

If there is no answer at all, or an answer with 500 or more without the header, the gateway cannot be reached. The client says so, and that the editor and the person's own agent work as before.

## What a client shows

| State | How the client knows it |
|---|---|
| Not signed in | It has no token, or one of the three errors with 401 |
| Who is signed in, credits, plan, models | `GET /v1/account` |
| What it may cost, and never more than | `POST /v1/estimate` |
| Where the words go | `data_goes_to` |
| Not enough credits | `not_enough_credits`, or `cap_credits` above `available` before it begins |
| The cap is close | `Bonekit-Closing` |
| Done, with its cost and what is left | The answer of `finish` |
| Past runs and what they cost | `GET /v1/runs` |
| The run failed | Its own knowledge, and `charged_credits` |
| The maker does not answer | `model_unavailable` |
| The gateway does not answer | No answer |

## What is written down

These are rules for both sides, also when something goes wrong, and also for a log that is only for finding mistakes.

**A client may log:** the time, the call, the status, the name of an error, the `run_id`, the `id` of the model, `purpose`, `result`, `check`, sizes, durations and credits.

**A client must not log:** tokens of any kind, `device_code`, `user_code`, what the person wrote, what the model answered, pictures, films, the content of the two files, names of characters, files and folders, `signed_in_as`, `account_id`, `device_label`, or the body of any error in a call to a model.

**A gateway may log:** the time, the call, the status, the name of an error, the `run_id`, the model, numbers of tokens, sizes, durations and a shortened IP address.

**A gateway must not log or keep** the content of requests and answers, and the maker's error texts, because they may quote the request. It must not log tokens and codes either, or an address or a value that it does not know, because words may stand in it.

## Against misuse

- Only models on the list, only with a run token, only up to the cap.
- A run token works for one run and ends with it, so a program that steals it gets little.
- A gateway may limit devices, runs at the same time, sizes, requests and credits for a day, for one account and for all. The client meets these limits as errors from the list above. The limit of devices shows on the page where the person says yes.

## Not in this protocol

Paying, signing up, invoices, taking money back, deleting an account and signing out other devices happen on pages in the browser. The rules for credits that end, for money back and for free runs belong to the service.

## Try it

`tests/gateway/fake.mjs` is a gateway without accounts, models or a network. It needs [Node](https://nodejs.org) 22 or newer, listens on `127.0.0.1` only, and has orders to bring about each error, described at its top. Of the forms of a model it speaks `openai-chat`, as a stream.

```sh
node tests/gateway/fake.mjs 8787
```

`tests/gateway.sh` holds it against this page, and ends in `GATEWAY OK`. The same tests can be given another gateway, with the token of an account that nobody uses meanwhile. They call a model there, so they cost some credits:

```sh
BONEKIT_TOKEN=… tests/gateway.sh https://gateway.example
```

They need a model with `openai-chat` there. The tests that bring about an error on purpose run only with the fake gateway, and say so.
