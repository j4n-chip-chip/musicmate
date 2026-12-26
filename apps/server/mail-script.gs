// Sends MusicMate's sign-in codes from your own Gmail.
// It lives at https://script.google.com, not on the server: see docs/hosting.md, step 4.
function doPost(e) {
  const { to, code } = JSON.parse(e.postData.contents);
  // Only sign-in codes can be sent, even if someone learns this script's address.
  if (!/^[a-z0-9]{4}-[a-z0-9]{4}$/.test(code) || !/^[^\s@,;<>]+@[^\s@,;<>]+$/.test(to)) {
    throw new Error("not a sign-in code");
  }
  MailApp.sendEmail({
    to,
    name: "MusicMate",
    subject: "Your MusicMate code",
    body: `Your MusicMate code is ${code}. It works for 15 minutes. If you did not ask for it, ignore this email.`,
  });
  return ContentService.createTextOutput("sent");
}
