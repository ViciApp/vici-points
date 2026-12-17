# Vici XP: TL;DR

**What:** Gameplay point system (symbol: **VXP**). Non-monetary, high-volume, zero friction.

**Total supply:** a target maximum, split across reserves: see [Tokenomics](TOKENOMICS.md#total-supply-and-allocation).

**Who earns:** Everyone. Every user, instantly, by participating.

---

## Reserves

Six reserves, one for each way of earning XP (forecast, onboarding, streaks,
leaderboard, campaign) plus a buffer for future features. Each has its own cap,
and all but the buffer refill automatically. Caps, shares and daily budgets:
[allocation](TOKENOMICS.md#total-supply-and-allocation) and
[daily emission budget](TOKENOMICS.md#daily-emission-budget) in Tokenomics.

No treasury, team, investor, or advisor reserves: those belong to [VICI](https://github.com/ViciApp/vici-icrc).

---

## Emission schedule

Generous in the first three years to bootstrap the gameplay loop, then a smaller
share, then a long tail: see the
[emission schedule](TOKENOMICS.md#emission-schedule) in Tokenomics.

---

## How it flows

```
Minter (auto, every hour)
  → checks each reserve's balance
  → below target? mint to refill (capped by lifetime max + rate limits)
  → reserve wallets stay funded

App backend (holds reserve wallets)
  → user predicts → XP from forecast reserve
  → user signs up → XP from onboarding reserve
  → user maintains streak → XP from streaks reserve
  → user places on leaderboard → XP from leaderboard reserve
  → user joins campaign → XP from campaign reserve

Users never interact with the minter. They just see XP arrive.
```

---

## Key design choices

- **Not money.** XP has no monetary value, is not traded, not redeemable.
- **Abundant.** Everyone earns. The goal is to make the gameplay loop feel rewarding.
- **Instant.** Swipe, predict, get feedback, see score change.
- **Minter is dumb.** It only refills wallets. The app decides who gets what.

---

## See also

- [Tokenomics](TOKENOMICS.md): full economic design
- [Minter README](src/minter/README.md): how the reserve system works
- [VICI Token](https://github.com/ViciApp/vici-icrc): the scarce reward/coordination token
