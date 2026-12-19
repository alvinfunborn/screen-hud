const fs = require("node:fs"), crypto = require("node:crypto");
const [kind, file, expected] = process.argv.slice(2);
const data = fs.readFileSync(file);
if(!/^[a-f0-9]{64}$/.test(expected)) throw Error("Missing publisher key");
const key=crypto.createPublicKey({key:Buffer.from("302a300506032b6570032100"+expected,"hex"),format:"der",type:"spki"});
function verify(domain,bytes,signature){
 if(!/^[0-9a-f]{128}$/.test(signature)||!crypto.verify(null,Buffer.concat([Buffer.from(domain+"\n"),bytes]),key,Buffer.from(signature,"hex"))) throw Error("Signature mismatch");
}
if(kind==="package"){
 const pkg=JSON.parse(data);
 if(pkg.proof.key!==expected)throw Error("Wrong publisher");
 verify("ScreenHUD/package/1",Buffer.from(pkg.payload),pkg.proof.signature);
}else if(kind==="index"){
 verify("ScreenHUD/index/1",data,fs.readFileSync(file+".sig","ascii").trim());
}else throw Error("Unsupported object");
