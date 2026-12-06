# 15. Federation and directory

This chapter explains how to run the federation between Notturni instances and the directory of platforms. It covers
the requirements, the enable and disable procedure, the DNS setup, the instance keys and their rotation, the link kinds
and states, the limits, the blocks, the sharing of spaces, the directory module, and the takeover of the directory
authority.

Federation in v1 is **search only**. An instance asks its linked peers for public posts that match a query and shows
links to the original pages on the peer. No remote content is copied into the database, and no remote content is proxied
through your instance. Remote results live only in a short cache.

The protocol and the endpoints are in [docs/API.md](../../../API.md#federation-between-instances-federation-module). The
configuration variables are in [docs/CONFIGURATION.md](../../../CONFIGURATION.md#federation). This chapter describes the
operator tasks.

## Contents

- [15.1 Concepts](#151-concepts)
- [15.2 Requirements](#152-requirements)
- [15.3 Enable and disable the federation module](#153-enable-and-disable-the-federation-module)
- [15.4 DNS setup of the instance key](#154-dns-setup-of-the-instance-key)
- [15.5 Instance keys: states and rotation](#155-instance-keys-states-and-rotation)
- [15.6 Compromised key: response procedure](#156-compromised-key-response-procedure)
- [15.7 Link kinds and modes](#157-link-kinds-and-modes)
- [15.8 Creating, accepting and removing links](#158-creating-accepting-and-removing-links)
- [15.9 Link states](#159-link-states)
- [15.10 Limits](#1510-limits)
- [15.11 Blocks](#1511-blocks)
- [15.12 Sharing a space](#1512-sharing-a-space)
- [15.13 Search: origin, hub and cache](#1513-search-origin-hub-and-cache)
- [15.14 Directory of instances](#1514-directory-of-instances)
- [15.15 Directory authority and takeover](#1515-directory-authority-and-takeover)
- [15.16 Audit events](#1516-audit-events)
- [15.17 Federation checklist](#1517-federation-checklist)

## 15.1 Concepts

- **Instance**: one Notturni installation, identified by its public host name (`NOCT_INSTANCE_FQDN`). Every federated
  identifier starts with this name.
- **Kind**: `platform` (the full product, many spaces and users) or `solo` (a personal installation). The kind comes from
  the deployment mode (see [2. Deployment modes](02-deployment-modes.md)).
- **Link**: a relation between two instances. The requester shares with the receiver. A link is one-way or two-way.
- **Instance key**: an Ed25519 key pair. The public part is published in DNS. The private part is stored sealed with
  `NOCT_SECRETS_KEY`.
- **Directory**: a list of platforms, published by one platform that holds the `directory` module (the **authority**).
  Other platforms keep a verified copy of that list.

## 15.2 Requirements

Check these points before you enable the module.

| Requirement | Why | What happens if missing |
| --- | --- | --- |
| `NOCT_SECRETS_KEY` set | The instance private key is sealed with it | Instance document and admin key routes answer `409` |
| `NOCT_INSTANCE_FQDN` set to a real host name | Identity and signature `keyid` | Module does not work as a federated peer |
| Public DNS name, `https` on port 443 | Peers reach you only over `https` on port 443, at public addresses, with no redirects and no system proxy | Peers cannot verify your keys or send requests |
| Reverse proxy that forwards `Host` unchanged | The request signature covers `@authority` | Signed requests from peers fail |
| TXT record `_notturni-federation.<host>` | Peers read your public key from it | Peers cannot verify your signatures |

Use a host name without port in production. Changing `NOCT_INSTANCE_FQDN` changes all federated identifiers. The design
accepts that breakage, so treat the name as permanent.

> **Warning:** `NOCT_INSTANCE_FQDN` is the identity of the instance. Choose it once. A change makes existing links and
> peers refer to an instance that no longer exists under that name.

Access logs of a reverse proxy can record the search text. The text is in the query string of
`GET /api/v1/federation/search` and of the origin search routes. The application does not log it. If your proxy keeps
access logs, turn query logging off for these paths or shorten the retention. See [12. Monitoring](12-monitoring.md) for
log handling.

### 15.2.1 Local two-stack test

To test two stacks on one machine, the configuration needs `NOCT_FEDERATION_ALLOW_PRIVATE=true`. This variable allows
private addresses, plain `http`, and `host:port` names. It is for development only. Each stack needs its own
`NOCT_INSTANCE_FQDN`, and each needs its own origin variables. The full procedure is in
[docs/CONFIGURATION.md](../../../CONFIGURATION.md#federation).

> **Warning:** Do not set `NOCT_FEDERATION_ALLOW_PRIVATE=true` on a production instance. It lets peers reach private
> addresses and removes the HTTPS requirement.

## 15.3 Enable and disable the federation module

The `federation` module is off by default. You switch it with the API. The admin dashboard has no toggle for modules.

```text
POST /api/v1/admin/modules/federation/enable
POST /api/v1/admin/modules/federation/disable
```

Only a Super Admin can call these routes. See [8. Modules](08-modules.md) for the module model and for the dependency
rules.

- **Enable**: the module creates the first instance key at startup and on enable. The admin view then shows the TXT record
  to publish. Publish it before you link with any peer.
- **Disable**: the federation jobs stop. Stored keys and links stay in the database. The code does not document how
  peers see a disabled instance, so plan the disable with the linked peers.
- `NOCT_MODULES` applies only at the first installation. After that, the module table in the database decides. See
  [4. Configuration](04-configuration.md).

> **Note:** Remove the links before you disable the module if you want the peers to learn of the removal. A removal sends
> a revocation attempt (see [15.8](#158-creating-accepting-and-removing-links)).

## 15.4 DNS setup of the instance key

Publish a `TXT` record for `_notturni-federation.<host>`, where `<host>` is `NOCT_INSTANCE_FQDN` without port. The value
has this form:

```text
v=nf1; k=ed25519; kid=<kid>; p=<public key>
```

- The admin view shows the exact value in the **Keys** card (`/admin/federazione`). The same data is in
  `GET /api/v1/admin/federation/keys`. Copy the value from there. Do not write it by hand.
- The `kid` must match the `kid` in the instance document (`GET /api/v1/federation/instance`).
- Unknown tags are ignored. A tag that appears twice makes the record invalid.
- Use a low TTL (for example 300 seconds) before a planned rotation. Peers then see the new key quickly.
- `NOCT_DNS_SERVER` sets the resolver that the instance uses to read peer records. If it is empty, the first system
  resolver is used.

The admin view and the **dnssec** field of a link show whether the resolver set the AD flag on the answer. Notturni does
not validate DNSSEC. The signal has meaning only with a validating resolver on a trusted path. It never changes trust.

## 15.5 Instance keys: states and rotation

Each key has one of four states:

| State | Published in DNS | Signs requests | Private key | Meaning |
| --- | --- | --- | --- | --- |
| `pending` | No | No | Stored | New key, waiting for its TXT record |
| `active` | Yes | Yes | Stored | Current key |
| `retiring` | Yes, until `not_after` (7 days) | No | Erased at expiry by the `keys_maintenance` job (daily) | Old key, still trusted for 7 days |
| `compromised` | No | No | Erased at once | Key that must not be trusted |

- At most 8 live keys exist at one time. Live keys are `active`, `pending` and `retiring` keys that have not expired.
- `usable` in `GET /api/v1/admin/federation/keys` is `false` when the stored private key does not open with the current
  `NOCT_SECRETS_KEY`. A key that is not usable cannot sign. Changing `NOCT_SECRETS_KEY` without a migration of the sealed
  data makes the active key unusable. The code does not document a recovery for this case. Restore the previous value of
  the variable before you change anything else.

### 15.5.1 Planned rotation

1. Lower the TTL of the current TXT record. Wait for the old TTL to pass.
2. Call `POST /api/v1/admin/federation/keys/rotate` with a step-up token. The call returns `201` and creates a `pending`
   key.
3. Publish the TXT record of the new key next to the old one. The old record stays in place.
4. Wait for the `reconcile` job (every 5 minutes). It activates the new key when its TXT record is visible. You can also
   call `POST /api/v1/admin/federation/keys/activate` (step-up, 10 calls per minute).
5. Remove the TXT record of the old key after its `not_after`.

Peers accept the old key for 7 days after the rotation. After that they accept only the new key.

A `pending` rotation has no step to cancel it directly. To discard a pending key, mark its `kid` as compromised (see
[15.6](#156-compromised-key-response-procedure)). Discard a pending key only when it was created by mistake.

## 15.6 Compromised key: response procedure

Use this procedure when a private key or the sealing key is exposed, or when you suspect that it is. It is part of the incident response in
[14.13](14-gdpr-and-compliance.md#1413-nis2-notes). It is irreversible.

1. Call `POST /api/v1/admin/federation/keys/compromise` with body `{"kid": "<kid>"}` and a step-up token. The key is erased
   at once.
2. If the compromised key was the active key, the code discards any pending key and creates a replacement key. Read the
   replacement `kid` from `GET /api/v1/admin/federation/keys`.
3. Remove the TXT record of the compromised key.
4. Publish the TXT record of the replacement key at once.
5. Inform the instances that have links with you.

Effects on peers:

- Peers accept the old key until their next verification, which can take up to 1 hour.
- Peers cannot verify the new key until its TXT record is visible to them. A peer that refreshed less than 5 minutes ago
  waits for its next allowed refresh.
- Expect up to about 5 minutes without search on peers that verified the compromised key.

## 15.7 Link kinds and modes

Both instances must allow the pair of kinds. The requester is the instance that sends the link request.

| Requester | Receiver | Allowed modes | Condition |
| --- | --- | --- | --- |
| platform | platform | one-way or two-way | None |
| solo | platform | one-way only (the solo instance searches the platform) | Platform has `accept_solo_joins` on |
| solo | solo | two-way only | Receiving solo instance has `accept_solo_joins` on |
| platform | solo | refused (`kind_not_allowed`) | Not allowed |

- **One-way**: the requester searches the receiver. The receiver does not search the requester.
- **Two-way**: each side searches the other.
- A receiver that accepts a two-way request as one-way sees `downgraded: true`. The requester is notified and can revoke.

`accept_solo_joins` is a setting of the platform or the solo instance. It is off by default. Read and change it with
`GET|PATCH /api/v1/admin/federation/settings`. A change needs a step-up token. The instance document reports it in
`accepts.solo_joins`. A solo instance reports `platform_links` as `false`.

A solo instance joins at most `NOCT_FEDERATION_MAX_JOINS` platforms (default 5).

Joining does not share anything. The owner of each space decides whether it is shared (see [15.12](#1512-sharing-a-space)).

## 15.8 Creating, accepting and removing links

<!-- SCREENSHOT: Federation page `/admin/federazione` with the Keys card and the Links card -->
<!-- ![Federation page `/admin/federazione` with the Keys card and the Links card](../../images/en/15-federation-and-directory-1.png) -->

Link requests are sent and answered through the **Links** card of `/admin/federazione`, or through the admin routes in
[docs/API.md](../../../API.md#federation-between-instances-federation-module).

- **Request**: the requester creates a `pending_out` link. The receiver sees it as `pending_in`.
- **Accept**: the receiver accepts the request. The link becomes `active`. The requester learns the decision at its
  next `reconcile` run. A request accepted by the receiver becomes searchable at the receiver's first search.
- **Reject**: the receiver rejects the request. The link becomes `rejected`.
- **Remove**: the instance that removes the link sends one revocation attempt to the peer. The peer learns of the removal
  at its next `reconcile` run. Revocation notices stop after 5 failed attempts.

Operational notes:

- A new link can take about 5 minutes to become active and searchable.
- The `reconcile` job runs every 5 minutes. It fetches the decisions of peers, applies remote revocations, expires old
  requests and retries revocation notices. It handles up to 20 seconds per unreachable peer.
- Pending requests expire. An expired request has the state `expired`.
- Deleting a link also removes its cooldown and its count for the 24-hour cap.
- Closed link rows (`rejected`, `cancelled`, `expired`, `revoked`) have no retention period in the code.

## 15.9 Link states

| State | Meaning |
| --- | --- |
| `pending_out` | Requested by this instance, waiting for the peer |
| `pending_in` | Received from the peer, waiting for your decision |
| `active` | Both sides agreed. The link is used for search |
| `rejected` | The receiver refused the request |
| `cancelled` | The requester withdrew the request |
| `expired` | A pending request was not answered in time |
| `revoked` | One side removed the link |

Only `active` links take part in search. The error `link_state` answers when an action does not fit the current state.

## 15.10 Limits

Limits protect the instance and its peers. The variables are in [docs/CONFIGURATION.md](../../../CONFIGURATION.md#federation).

| Variable | Default | Effect |
| --- | --- | --- |
| `NOCT_FEDERATION_MAX_LINKS` | `10` | Open links of a platform, in any direction (active links and own pending requests). `0` allows none. An invalid value stops the startup |
| `NOCT_FEDERATION_MAX_PLATFORM_LINKS` | `5` | Open links with other platforms |
| `NOCT_FEDERATION_MAX_SOLO_LINKS` | `5` | Open links with solo installations |
| `NOCT_FEDERATION_MAX_JOINS` | `5` | Platforms that a solo installation joins |
| `NOCT_FEDERATION_MAX_FANOUT` | `25` | Peers asked by one federated search. The value is clamped to 0-25. `0` sends no search |

Error codes for limits: `link_limit` (the cap is reached), `link_exists` (a link with the same peer already exists),
`link_cooldown` (a new request to the same peer is blocked for a period), `too_many_pending` (too many pending
requests).

## 15.11 Blocks

A block is local to the instance that makes it.

- Blocking an instance removes its entry from your directory copy. If you are the directory authority, the block also
  removes the entry from your authority list.
- The linked peers of the blocking instance receive a **block notice**. The notice is stored as a `proposal`. It applies
  only after a Super Admin confirms it (`POST .../notices/{id}/confirm`, step-up). A dismissed notice applies nothing.
- Requests from a blocked name are refused with `403 federation_forbidden` before the signature check. A caller who claims
  a blocked name can learn that it is blocked.
- A blocked peer keeps its link `active` until the link is removed. Your side does not use the link. The peer side is
  not revoked by your `403`. Only the peer's `link_inactive` response changes that.
- While the link exists, a rejoin from the blocked peer gets `link_exists`.

## 15.12 Sharing a space

Sharing is opt-in per space and is set by the owner of the space.

- Endpoints: `GET /api/v1/blogs/{slug}/federation` and `PUT /api/v1/blogs/{slug}/federation` (alias `/spaces/{slug}/federation`).
  Body: `{"shared": true}` or `{"shared": false}`.
- The default is off on every instance. This includes the primary space of a solo instance.
- Only **public** posts are shared. A post with search indexing off is never shared. Every space of a portal with
  `noindex` is never shared.
- The answer carries `effective` and `reason`. Possible reasons: `deleted`, `suspended`, `paused`, `not_public`,
  `search_indexing_off`, `experimental_kind`, `owner_changed`, `not_enabled`.
- Switching sharing on for a space that is not shareable returns `409 space_not_shareable`.
- The owner's choice stores the owner's user id and the id of the last editor. A transfer back to the recorded owner makes
  that owner's old choice valid again. A deactivated owner account does not stop sharing.
- Switching sharing off stops new results at once. It does **not** remove results that the hub has already cached. The
  cache expires after at most 60 minutes (see [15.13](#1513-search-origin-hub-and-cache)).

## 15.13 Search: origin, hub and cache

Federated search has two sides.

**Origin** (the instance that holds the content). It answers signed requests from peers:

- `GET /api/v1/federation/search/posts?q&limit&offset`: `q` has 1 to 200 characters after trimming. `limit` defaults to
  and is capped at 20. `offset` is capped at 1000. A larger offset returns an empty answer.
- `GET /api/v1/federation/spaces?limit&offset`: `limit` is capped at 50, `offset` at 10000.
- Both answer JSON arrays. The query has a 1.5 second limit. If it takes longer, the answer is `503 federation_unavailable`.
- The shared fields are: title, plain-text excerpt (from the first 20000 characters of the post, at most 300 characters),
  public author name, locale, date, a URL on `NOCT_INSTANCE_FQDN`, and the space id, slug, title and kind.

**Hub** (the instance that the user asks). It sends the query to its active peers:

- `GET /api/v1/federation/search?q&cursor` (public, on platform and solo). It returns `{items, next_cursor, partial}`.
- `partial` lists the instances that failed or were skipped. A result can be partial without any error on your side.
- Each item shows its source instance. The response has `Cache-Control: no-store`.
- The hub allows 20 requests per minute per IP address.
- On a solo instance the result is empty when no active link exists. The status is `200`, not `404`.
- The hub asks at most `NOCT_FEDERATION_MAX_FANOUT` peers for each search.

**Cache.** Remote results are kept only in memory, for at most 15 minutes. With Redis, they are kept for at most 60 minutes.
A changed or deleted post can therefore stay in hub results until the cache expires.

**Signed requests between instances.** Peers call each other with HTTP Message Signatures (RFC 9421) and `Content-Digest`
(RFC 9530). The main rules are:

- `created` must be within 300 seconds of the receiver's clock. `expires` must be at most 300 seconds after `created`.
- The receiver keeps each nonce for 602 seconds. A replayed request fails.
- The body limit is 16 KiB. The response limit is 128 KiB. Only paths under `/api/v1/federation/` are accepted.
- Peer keys are cached for 1 hour. A failed lookup is cached for 60 seconds.
- Per peer: 5 key fetches per minute. Globally: 60 per minute.

Error codes on peer-facing calls:

| Code | HTTP | Meaning |
| --- | --- | --- |
| `federation_version` | 400 | Missing or unsupported `notturni-federation-version` header |
| `federation_invalid` | 400 | Invalid body or parameters |
| `federation_unauthorized` | 401 | Signature not accepted (bad signature, digest, nonce, or time window) |
| `federation_forbidden` | 403 | Refused, for example for a blocked peer |
| `federation_body_too_large` | 413 | Body over 16 KiB |
| `federation_rate_limited` | 429 | Per-peer or per-IP limit reached |
| `federation_unavailable` | 503 | Temporarily unavailable, for example Redis down with an unverified peer |

> **Note:** With Redis unavailable, a peer whose key is unverified, or whose cache has expired, cannot be verified. The
> request fails closed. A cached GET is accepted without nonce or rate-limit checks. With the in-memory cache, nonces are
> lost on restart. A replay is then possible for up to 600 seconds after the restart.

## 15.14 Directory of instances

The directory has two roles. Both work on platforms only. On a solo instance they are inactive: the routes answer
`404 directory_inactive` and no job runs.

- **Copy and registration** (any platform with `federation`). The platform keeps a verified copy of the signed snapshot of
  the directory authority. With the opt-in, it also registers itself with that authority.
- **Authority** (module `directory`, off by default, requires `federation`). The platform accepts registrations from other
  platforms and publishes a signed snapshot.

### 15.14.1 Copy and registration settings

- `NOCT_DIRECTORY_URL` sets the authority. Use `https://host` (a trailing `/` is accepted). The default is
  `https://directory.notturni.eu`. `http` and `host:port` need `NOCT_FEDERATION_ALLOW_PRIVATE`.
- An invalid value shows as `url_invalid` in the admin view. The stored value does not change.
- If the URL names your own instance, the code reports `url_is_local` and treats the instance as having no authority.
- `NOCT_DIRECTORY_REGISTER=true` is the opt-in for registration. An invalid description or invalid languages give
  `config_invalid`, and nothing is sent.
- Registration renews every 24 hours. After a failure, it retries after 1 hour.
- Turning the opt-in off, or changing the URL, sends a removal to the old authority at each run until the authority
  accepts it. Removals that the old authority never accepts are retried every 15 minutes. They stay listed under
  `pending_removals`.
- `NOCT_DIRECTORY_AUTHORITY_KEY` pins the authority key. A copy signed with any other key is refused (`key_pin_mismatch`),
  and the stored copy is kept. The pin does not affect registration.
- The copy is refreshed every 6 hours, or 1 hour after a failure, plus 0 to 30 minutes of jitter. A refused update keeps
  the stored copy. The admin page shows its age and warns when it is stale.

### 15.14.2 Authority settings and maintenance

- `NOCT_DIRECTORY_MAX_PER_DOMAIN` (authority only) limits the entries per registrable domain. The count uses the Public
  Suffix List compiled into the binary. The list changes only with a dependency update.
- With `NOCT_FEDERATION_ALLOW_PRIVATE`, IP addresses and single-label names count as their own domain.
- An update of an existing entry is never refused by the cap.
- Maintenance runs every 5 minutes on the authority. It checks 20 entries that were not checked for 24 hours. An entry that
  fails for 7 days is listed as `unreachable`. After 30 days it is removed.
- A solo instance, a blocked instance, or a display name over 120 characters is removed at once.
- A block of an instance on the authority marks its entry through a database trigger. Unblocking does not restore the
  entry. A new registration is needed.

### 15.14.3 Owner actions for `directory.notturni.eu`

These steps are not done by the code. The operator of the public directory must do them.

1. Publish the TXT record `_notturni-federation.directory.notturni.eu` with the `p=` value of the active authority key.
   Platforms verify the authority through this record and the instance document. Without it, the copy is refused as
   `authority_unverified`.
2. Enable DNSSEC on the DNS zone that holds `directory.notturni.eu`. Notturni reads the AD flag of the resolver only as a
   signal. It does not validate DNSSEC.

## 15.15 Directory authority and takeover

The directory authority role can move from one platform to another. Use this procedure. Do not change `NOCT_DIRECTORY_URL`
on the other platforms first.

1. On the new platform, keep a copy of the directory. Enable `federation` only.
2. On the new platform, enable the `directory` module.
3. On the new platform, take over the authority. Use the **Takeover** action in `/admin/federazione` or
   `POST /api/v1/admin/federation/directory/takeover`. The call needs a Super Admin and a step-up token. The rate limit is
   5 calls per minute per user.
4. On every other platform, set `NOCT_DIRECTORY_URL` to the new authority and restart the instance.

Takeover details:

- A platform that started with `directory` active has no copy. It must run once with the module off before it can take over.
- Takeover imports the entries of the copy in snapshot order. Blocked, local and already listed instances are skipped.
- When the per-domain cap is reached, takeover keeps the first entries of the copy. These are the oldest registrations.
- The answer shows the new sequence number, the previous authority, the imported and skipped counts, and the age of the
  replica. `409` answers mean that there is no replica (`directory_no_replica`), that the replica is not valid
  (`directory_replica_invalid`), or that the directory was already taken over (`already_taken_over`).

> **Warning:** Takeover changes the authority that the platforms trust. Plan the change of `NOCT_DIRECTORY_URL` on all
> platforms in the same window. A platform that still points at the old authority does not receive the new snapshot.

## 15.16 Audit events

Federation and directory actions write audit records. Read them in the audit register (`/admin/registro`) (see
[6.9](06-admin-dashboard.md#69-audit-register-adminregistro)). The retention rules are in [13.9](13-maintenance-and-upgrades.md#139-audit-log-maintenance).

| Instance role | Events |
| --- | --- |
| Authority | `directory.registered`, `directory.delisted`, `directory.removed`, `directory.takeover` |
| Registering platform | `federation.directory_registered` (first accepted registration per authority), `federation.directory_unregistered` |

Key rotation and compromise, link requests and changes, and block notices are also recorded. Check the audit log after
each procedure in this chapter.

## 15.17 Federation checklist

- [ ] `NOCT_SECRETS_KEY` is set and stored in your secret store (see [10.11](10-security.md#1011-secrets-what-they-are-and-how-to-protect-them)).
- [ ] `NOCT_INSTANCE_FQDN` is the final public host name, without port.
- [ ] The TXT record `_notturni-federation.<host>` has the value from the admin keys view.
- [ ] The reverse proxy forwards the `Host` header and does not redirect the federation routes.
- [ ] Query logging is off, or short, for `/api/v1/federation/search`.
- [ ] `NOCT_FEDERATION_ALLOW_PRIVATE` is not set on production.
- [ ] Each space is shared only when its owner has chosen so.
- [ ] You know the procedure in [15.6](#156-compromised-key-response-procedure) and who runs it.
- [ ] For the directory authority: the TXT record and DNSSEC for the authority host are in place.

For problems with links, keys or the directory, see [16. Troubleshooting](16-troubleshooting.md).

---

Previous: [14. GDPR and compliance](14-gdpr-and-compliance.md) · [Index](../README.md) · [Next: 16. Troubleshooting](16-troubleshooting.md)
