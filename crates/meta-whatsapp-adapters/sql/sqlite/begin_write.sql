-- Begins every write transaction of the SQLite stores (kv and
-- conversation): SQLite's write lock first, so that what a write reads
-- cannot change before it commits. No parameters.
BEGIN IMMEDIATE
