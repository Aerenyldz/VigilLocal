import { renderBlockedPage } from "./blocked_view";

const id = new URLSearchParams(location.search).get("id") ?? "";
void renderBlockedPage(document, id, { navigate: (url) => location.replace(url) });
