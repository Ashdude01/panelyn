# आर्किटेक्चर

29 दिसंबर 2026 का प्रस्ताव। "नया कोड, scratch से" तय है। तकनीक भी तय है: backend Rust में, UI TypeScript और React में। सारा कोड AI से लिखा जाएगा। बाकी चुनाव प्रस्ताव हैं।

## लक्ष्य

- **मज़बूत (robust):** कोई काम आधा न छूटे, और पैनल रुके तो भी साइटें चलती रहें।
- **बढ़ सकने वाला (scalable):** एक सर्वर से शुरू हो, बाद में कई सर्वर बिना दोबारा लिखे जुड़ें।
- **आगे तक चलने वाला (future proof):** नया Linux, web server, ऐप, भाषा या payment gateway जोड़ने पर core न बदलना पड़े।

## मुख्य फ़ैसले

| फ़ैसला | क्या | वजह | कीमत |
| --- | --- | --- | --- |
| ढाँचा | एक modular monolith और अलग agent; microservices नहीं | ग्राहक के सर्वर पर कम RAM और आसान इंस्टॉल | module की सीमाएँ टेस्ट से बचानी होंगी |
| मनचाही स्थिति (desired state) | डेटाबेस बताता है कि क्या होना चाहिए; agent सर्वर को वैसा बनाता है | फ़ेल काम दोहराया जा सकता है, बिगड़ा config सुधर सकता है | शुरू में ज़्यादा काम |
| agent से बात | पहले दिन से versioned RPC; एक सर्वर पर Unix socket, कई पर mTLS | multi-server में वही agent चलेगा | protocol पुराने वर्ज़न के साथ भी चलाना होगा |
| डेटा | SQLite, storage interface के पीछे; multi-server पर PostgreSQL | शुरू में हल्का | हर query दोनों पर टेस्ट करनी होगी |
| API पहले | UI, CLI, billing और MCP सब एक ही API इस्तेमाल करें | कोई फीचर UI में बंद न रहे | API पहले डिज़ाइन करनी होगी |

## हिस्से

```text
Web UI (React)      CLI      बाहरी टूल (billing, MCP)
        \            |            /
         v           v           v
        API (/api/v1, OpenAPI से परिभाषित)
        |
Control plane (बिना root)
  modules: identity, accounts, sites, ssl, databases, dns,
           mail, backup, apps, billing, notify, audit
  job engine: कतार, retry, rollback, progress
  state store: SQLite, बाद में PostgreSQL
        |
        |  typed, versioned RPC (सिर्फ़ तय कमांड)
        v
Agent (root, हर सर्वर पर एक)
  validator -> executor -> reconciler -> audit log
  adapters: os, web, php, db, mail, dns, firewall, runtime
        |
        v
nginx, PHP-FPM, MariaDB, Postfix, PowerDNS, Podman
```

## मज़बूती कैसे आएगी

- **हर बदलाव एक job है।** उसके कदम डेटाबेस में लिखे जाते हैं। पैनल बीच में restart हो तो काम वहीं से आगे बढ़े या पूरा वापस हो।
- **हर कदम idempotent है।** दो बार चलाने पर नतीजा वही रहे।
- **एक साइट पर एक समय में एक ही बदलाव** (resource lock), ताकि दो काम एक config न बिगाड़ें।
- **config सुरक्षित तरीके से बदले:** नई फ़ाइल बनाओ, जाँचो, एक झटके में बदलो, reload करो; फ़ेल हो तो पुरानी लौटाओ।
- **reconciler** तय समय पर असली स्थिति को डेटाबेस से मिलाए और फ़र्क बताए या सुधारे।
- **पैनल रास्ते में नहीं आता।** साइट का traffic सीधे nginx से जाता है।

## सुरक्षा की सीमाएँ

सुरक्षा पहली प्राथमिकता है; पूरा विवरण [security.md](security.md) में है।

- control plane को भरोसेमंद न मानें: agent हर इनपुट खुद जाँचे, path और नाम allowlist से मिलाए, shell न चलाए।
- हर account का अपना Linux user, PHP-FPM pool और cgroup सीमा।
- key और token encrypted रहें; master key डेटाबेस के बाहर।
- audit log में सिर्फ़ जोड़ा जाए; उसकी कॉपी सर्वर से बाहर भेजी जा सके।
- रिलीज़ signed हों; अपडेट से पहले signature जाँचा जाए।

## बढ़ने का रास्ता

| चरण | रूप | क्या जुड़ता है |
| --- | --- | --- |
| पहला हिस्सा से v1 | control plane और agent एक ही सर्वर पर | कुछ नहीं |
| v1 के बाद | एक control plane, कई agents | agent का enrollment, mTLS, PostgreSQL, server चुनना |
| बड़े होस्ट | अलग web, database, mail और DNS सर्वर | agent की भूमिकाएँ, साइट migration, control plane की दूसरी कॉपी |

v1 में multi-server नहीं बनेगा, पर हर साइट और account के रिकॉर्ड में `server_id` शुरू से रहे।

## आगे के बदलावों के लिए जगह

- **adapter interface:** नया Linux परिवार, web server (जैसे OpenLiteSpeed), DNS या payment gateway एक नया adapter है।
- **ऐप manifest:** नया ऐप एक फ़ाइल है, कोड का बदलाव नहीं।
- **events:** `site.created` जैसी घटनाओं पर notify, billing और webhooks जुड़ें।
- **API और agent protocol के वर्ज़न:** agent पिछले एक वर्ज़न के control plane के साथ भी चले।
- **डेटाबेस migration:** हर बदलाव क्रम वाली फ़ाइल में; अपडेट से पहले snapshot।
- **भाषाएँ:** backend सिर्फ़ संदेश की key और मान भेजे; शब्द अनुवाद फ़ाइलों से आएँ।

## कोड का ढाँचा

```text
crates/panel/     control plane
crates/agent/     root agent
crates/cli/       panelctl
crates/protocol/  agent और panel के साझा types, versioned
crates/modules/   हर module अलग crate; दूसरे के table सीधे न पढ़े
crates/jobs/      job engine
crates/store/     storage interface और migrations
crates/adapters/  os, web, php, db, mail, dns
api/              OpenAPI की परिभाषा
web/              React UI
locales/          अनुवाद
installer/
tests/e2e/        नई VM पर पूरा इंस्टॉल
```

## पहले हिस्से में इसमें से क्या बनेगा

identity, sites और ssl modules; job engine; SQLite; agent के os, web, php और firewall adapters; `/api/v1`; हिंदी और अंग्रेज़ी। reconciler पहले हिस्से में सिर्फ़ फ़र्क बताए, सुधारना बाद में।

## अभी तय करना है

- Rust की libraries (प्रस्ताव: Tokio, Axum, sqlx)।
- CI कहाँ चलेगा।

speed के लक्ष्य [प्लान](plan.md) में हैं। उन्हें नापा जाना बाकी है।
