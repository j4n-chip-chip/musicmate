# Takedown process (shared scores)

Every shared page has "Report a copyright problem". Requests are kept in the
table `takedown_requests`, and the server logs a `takedown request` warning.

Whoever runs the server, within a few days of each request:

1. Read it: `SELECT * FROM takedown_requests ORDER BY created_at;`
2. Look at the score: `SELECT title, musicxml, owner FROM shares WHERE id = '<share_id>';`
3. If the claim looks right, remove the link: `DELETE FROM shares WHERE id = '<share_id>';`
   The page, the music file and the sound stop working at once.
4. Answer the person at the email they gave.

This is not legal advice; get the short legal review in the build plan (Part F)
before the public release.
