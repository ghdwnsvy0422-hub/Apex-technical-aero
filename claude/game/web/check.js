const { chromium } = require("playwright");
const fs = require("fs");
const http = require("http");

const ARGS = ["--enable-unsafe-webgpu", "--use-angle=vulkan", "--use-vulkan=swiftshader", "--enable-features=Vulkan", "--disable-vulkan-surface", "--use-webgpu-adapter=swiftshader", "--ignore-gpu-blocklist"];

(async () => {
  const server = http.createServer((_, answer) => answer.end("<body></body>")).listen(0);
  const browser = await chromium.launch({ args: ARGS });
  const page = await browser.newPage();
  await page.goto(`http://localhost:${server.address().port}/`);
  let bad = 0;
  for (const path of process.argv.slice(2)) {
    const told = await page.evaluate(async (code) => {
      const device = await (await navigator.gpu.requestAdapter()).requestDevice();
      const info = await device.createShaderModule({ code }).getCompilationInfo();
      return info.messages.map(({ type, lineNum, message }) => ({ type, lineNum, message }));
    }, fs.readFileSync(path, "utf8"));
    const lines = fs.readFileSync(path, "utf8").split("\n");
    for (const { type, lineNum, message } of told) console.log(`${path}:${lineNum} ${type}: ${message}\n    ${lines[lineNum - 1]}`);
    bad += told.filter(({ type }) => type === "error").length;
  }
  console.log(`${bad} errors`);
  await browser.close();
  server.close();
  process.exit(bad ? 1 : 0);
})();
