// Offline preview uses only the same synthetic data as the browser build.
import {readFileSync,writeFileSync} from "node:fs";
const target=process.argv[2];
if(!target)throw Error("미리보기 HTML을 저장할 경로가 필요합니다.");
const read=path=>readFileSync("dist"+path,"utf8");
let html=read("/index.html");
html=html.replace(/<link rel="stylesheet"[^>]*href="([^"]+)"[^>]*>/g,(_,path)=>"<style>"+read(path)+"</style>");
let entry="";
html=html.replace(/<script type="module"[^>]*src="([^"]+)"[^>]*><\/script>/g,(_,path)=>{
 entry=read(path).replaceAll("</script>","<\\/script>");return "";
});
if(!entry)throw Error("Build entry missing");
html=html.replace("</body>",()=>'<script type="module">'+entry+"</script></body>");
html=html.replace(/\/assets\/[\w.-]+\.svg/g,path=>"data:image/svg+xml;base64,"+readFileSync("dist"+path).toString("base64"));
writeFileSync(target,html);
