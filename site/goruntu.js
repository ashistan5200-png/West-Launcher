/* Paylaşılan ekran görüntüsü: goruntu?g=<kullanıcı>~<kod>.<uzantı> */
(() => {
  const $ = (id) => document.getElementById(id);
  const g = new URLSearchParams(location.search).get("g") || "";
  const m = g.match(/^([0-9a-f-]{36})~([0-9a-f]{12})\.(png|jpg)$/);
  const fail = () => { $("frame").hidden = true; $("bar").hidden = true; $("failed").hidden = false; };
  if (!m) return fail();
  const url = `${window.WEST.supabaseUrl}/storage/v1/object/public/media/${m[1]}/shots/${m[2]}.${m[3]}`;
  const img = $("shot");
  img.onload = () => { $("frame").hidden = false; $("bar").hidden = false; };
  img.onerror = fail;
  img.src = url;
  $("raw").href = url;
})();
