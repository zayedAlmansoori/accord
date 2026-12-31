# E. Session lookup and compact hints

Parent b157c55. Batch 6 with the same 132-record construction. All
24 calls delivered. Direct 0/8, full and short 8/8 each, both 34/34
rows with identical selected roots. Full vs short inputs 5689 to 4185
bytes. Median end-to-end 8108 to 8738 ms, p95 15706 to 15078 ms.
No established wall-clock or billing benefit. Earlier replays passed.

Use Session.get(notes, scope, worker, query) then hints(selected,
compact=True). Clear on revocation or end. Unit checks cover context,
identity, mutation and deletion. Seven alternating paired batches of
50 cycles over eight queries, warm session. Median per lookup 173.22
to 12.92 microseconds. This is a retrieval cache only.

Mean microseconds per lookup in batch order, rounded to two decimals

- Full 243.77, 173.22, 166.49, 178.65, 175.17, 163.34, 163.08
- Cached 21.51, 22.24, 13.02, 12.60, 12.92, 12.83, 12.39
