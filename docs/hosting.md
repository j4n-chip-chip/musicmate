# Putting the server online for free

Three free services, all without a payment card (checked 2026-12-26):

| Part | Service | Free limit |
|---|---|---|
| Server | [Render](https://render.com/docs/free) | 750 hours a month; sleeps after 15 quiet minutes, takes about a minute to wake |
| Database | [Neon](https://neon.com/pricing) | 1 GB, 100 compute hours a month, no end date |
| Login emails | your Gmail, through [Google Apps Script](https://developers.google.com/apps-script/guides/services/quotas) | about 100 emails a day |

Uploaded pages need lasting storage (like Cloudflare R2) only once scanning goes live.

## Step 1. Make the database (Neon)

1. Open <https://console.neon.tech> and make a new project. Name: `musicmate`. Region: Singapore.
2. Press **Connect** and turn **Connection pooling** off.
3. Copy the line that starts with `postgresql://`. It holds a password: paste it only in step 2, never in chat or code.

## Step 2. Start the server (Render)

1. Open <https://render.com/deploy?repo=https://github.com/j4n-chip-chip/musicmate>. Render reads `render.yaml` and shows one free service.
2. Paste the Neon line in the box **DATABASE_URL**.
3. Press **Apply** (or **Deploy**). The first build is slow, because it builds everything from the start.

## Step 3. Check it

Open the server's address with `/health` at the end, like `https://musicmate-server.onrender.com/health`. You should see `{"status":"ok"}`. The first try after a quiet time takes about a minute.

## Step 4. Let people sign in (Gmail)

The codes come from your own Gmail address, so people who sign in can see it. Use a normal `@gmail.com` account; school and work accounts may block this.

1. Open <https://script.google.com> and press **New project**. Name it `musicmate`.
2. Delete what is there, paste all of [`apps/server/mail-script.gs`](../apps/server/mail-script.gs) and save.
3. Press **Deploy**, then **New deployment**. Press the gear and pick **Web app**. Set **Execute as** to **Me** and **Who has access** to **Anyone**. Press **Deploy**.
4. Google asks for permission to send email as you. It warns that it has not checked the app, because you just made it: press **Advanced**, then **Go to musicmate**, then **Allow**.
5. Copy the **Web app** address, which ends in `/exec`. It is a secret: whoever has it can send codes from your Gmail. Paste it only in the next step.
6. On Render, open the service, then **Environment**. Add `MAIL_URL` with that address and save.
7. Press **Manual Deploy**.

Without `MAIL_URL`, the server works but signing in answers "not available".

## Later changes

The server does not update by itself, to save free build minutes. On Render, open the service and press **Manual Deploy**.
