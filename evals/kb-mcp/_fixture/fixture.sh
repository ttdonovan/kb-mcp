# shellcheck shell=bash
# Shared eval fixture, sourced by a case's seed.sh: a small team handbook and the collections.ron that indexes it.
set -euo pipefail
mkdir -p handbook/security handbook/ops handbook/people

cat > collections.ron <<'RON'
(
    collections: [
        (
            name: "handbook",
            path: "handbook",
            description: "The team handbook: security, operations and people practices",
            writable: false,
            sections: [
                (prefix: "security", description: "Security policies"),
                (prefix: "ops", description: "Running production"),
                (prefix: "people", description: "Joining and working on the team"),
            ],
        ),
    ],
)
RON

cat > handbook/security/audit-logging.md <<'MD'
---
title: Audit logging
description: What the platform records about access to customer data, and who may read it
tags: [security, compliance]
---
# Audit logging

Every read or change of customer data by a person or a service writes an audit event: who, what, when, and from where. Services write events through the shared audit client, never to their own log files.

## What is recorded

An event holds the actor, the action, the record's identifier, the time in UTC and the source address. Request bodies are never recorded, since they can hold customer data.

## Who may read the logs

Only the security team reads audit events directly. Anyone else asks the security team, with the reason, and the request itself is recorded.

## Keeping them

Audit events are kept for 400 days, then deleted by the nightly purge job. A legal hold, set by the security team, stops the purge for the records it names until the hold is lifted.
MD

cat > handbook/security/incident-response.md <<'MD'
---
title: Incident response
description: How to declare a security or availability incident and who leads it
tags: [security, incidents]
---
# Incident response

Anyone may declare an incident in the #incidents channel. The first responder becomes incident lead until they hand over. The lead opens a timeline document, assigns a communications owner, and decides when the incident is over.
MD

cat > handbook/ops/on-call.md <<'MD'
---
title: On-call
description: The weekly on-call rotation, paging and handover
tags: [ops, incidents]
---
# On-call

Each engineer is on call one week in six. A page must be acknowledged within 10 minutes; an unacknowledged page goes to the secondary. An on-call engineer who is paged for an incident joins it as first responder.
MD

cat > handbook/ops/postmortems.md <<'MD'
---
title: Postmortems
description: Reviewing an incident after it is over, without blame
tags: [ops, incidents]
---
# Postmortems

Every incident gets a written postmortem within five working days: the timeline, the causes, and actions with owners. Postmortems are blameless and are read aloud at the Thursday review.
MD

cat > handbook/ops/backups.md <<'MD'
---
title: Backups
description: What is backed up, how often, and how restores are tested
tags: [ops]
---
# Backups

Databases are snapshotted every hour and the snapshots kept for 35 days. A restore is tested every month on a copy of production.
MD

cat > handbook/people/onboarding.md <<'MD'
---
title: Onboarding
description: A new engineer's first two weeks
tags: [people]
---
# Onboarding

A new engineer pairs with a buddy for two weeks, ships a small change in the first week, and joins the on-call rotation after three months.
MD
