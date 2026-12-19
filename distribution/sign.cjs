// Windows publisher tool. Private material is stored with DPAPI for the current user.
const fs = require("node:fs"),
  path = require("node:path"),
  crypto = require("node:crypto");
const { execFileSync } = require("node:child_process");
const [mode, file] = process.argv.slice(2);
const dir = path.join(process.env.LOCALAPPDATA, "ScreenHUD-Publisher");
const secret = path.join(dir, "ed25519.dpapi");
function protect(input, operation) {
  const script =
    "Add-Type -AssemblyName System.Security; $data=[Convert]::FromBase64String([Console]::In.ReadToEnd()); [Convert]::ToBase64String([Security.Cryptography.ProtectedData]::" +
    operation +
    "($data,$null,[Security.Cryptography.DataProtectionScope]::CurrentUser))";
  return Buffer.from(
    execFileSync(
      path.join(process.env.SystemRoot, "System32/WindowsPowerShell/v1.0/powershell.exe"),
      ["-NoProfile", "-NonInteractive", "-Command", script],
      { input: input.toString("base64"), windowsHide: true },
    )
      .toString()
      .trim(),
    "base64",
  );
}
if (mode === "init") {
  fs.mkdirSync(dir, { recursive: true });
  const { privateKey } = crypto.generateKeyPairSync("ed25519");
  fs.writeFileSync(secret, protect(privateKey.export({ format: "der", type: "pkcs8" }), "Protect"), {
    flag: "wx",
  });
}
const key = crypto.createPrivateKey({
  key: protect(fs.readFileSync(secret), "Unprotect"),
  format: "der",
  type: "pkcs8",
});
const pub = crypto
  .createPublicKey(key)
  .export({ format: "der", type: "spki" })
  .subarray(-32)
  .toString("hex");
if (mode === "init" || mode === "public") {
  console.log(pub);
  process.exit(0);
}
if (!file) throw Error("Provide a package or index");
const data = fs.readFileSync(file);
function sign(domain, bytes) {
  return crypto.sign(null, Buffer.concat([Buffer.from(domain + "\n"), bytes]), key).toString("hex");
}
if (mode === "package") {
  const pkg = JSON.parse(data);
  if (pkg.format !== 1 || crypto.createHash("sha256").update(pkg.payload).digest("hex") !== pkg.sha256)
    throw Error("Invalid package");
  const out = JSON.stringify({
    ...pkg,
    proof: { key: pub, signature: sign("ScreenHUD/package/1", Buffer.from(pkg.payload)) },
  });
  if (Buffer.byteLength(out) > 1048576) throw Error("Package too large");
  fs.writeFileSync(file, out);
} else if (mode === "index") {
  fs.writeFileSync(file + ".sig", sign("ScreenHUD/index/1", data) + "\n");
} else throw Error("Use init, public, package or index");
