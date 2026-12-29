# होस्टिंग पैनल

होस्टिंग कंपनियों के लिए Linux सर्वर कंट्रोल पैनल (cPanel, Plesk, hPanel जैसी श्रेणी)। प्रोडक्ट का नाम Panelyn है (डोमेन और ट्रेडमार्क अभी पक्के नहीं), इसलिए नाम कोड में एक ही जगह रखें: `crates/protocol` में `PRODUCT_NAME`।

**अभी की स्थिति:** `docs/status.md` पढ़ें। backend, UI और installer चलते हैं; असली VM पर जाँच बाकी है।

## पहले क्या पढ़ें

- `HANDOFF.md`: क्या तय है, क्या खुला है, पहला काम और उसकी शर्तें। हर नए काम से पहले पढ़ें।
- `docs/architecture.md`: हिस्से, मज़बूती, सुरक्षा की सीमाएँ और कोड का ढाँचा। कोड लिखने से पहले पढ़ें।
- `docs/plan.md`: फीचर, Linux सपोर्ट, आर्किटेक्चर और चरण।
- `docs/market-research.md`: प्रतिद्वंद्वी, कीमतें, UI की सीख और मार्केट गैप। UI या पोज़िशनिंग के काम पर पढ़ें।

## काम का तरीका

- यूज़र से सरल हिंदी में बात करें। कोड, कमेंट और commit संदेश अंग्रेज़ी में लिखें।
- `HANDOFF.md` के "खुले फ़ैसले" यूज़र के हैं। उन्हें तय मानकर आगे न बढ़ें; ज़रूरत पड़ने पर सुझाव के साथ पूछें और जवाब उसी फ़ाइल में लिखें।
- एक समय में एक ही चरण बनाएँ। अगला चरण तब, जब पिछले की शर्त टेस्ट से पास हो।
- जब build, test या lint का कमांड बने, उसे इस फ़ाइल में जोड़ें।

## तकनीक

backend Rust में, UI TypeScript और React में। सारा कोड AI लिखेगा, इसलिए टेस्ट के बिना कोई काम पूरा न मानें।

## कमांड

सारी जाँच (fmt, clippy, test, cargo deny, release build) Docker में:

```powershell
powershell -File scripts/check.ps1
```

UI (`run dev` नकली डेटा से चलता है; `run dev:real` इसी मशीन के पैनल से):

```powershell
npm --prefix web install
```

```powershell
npm --prefix web run dev
```

```powershell
npm --prefix web run build
```

दोनों Linux पर पूरा इंस्टॉल टेस्ट (Docker Desktop चालू हो):

```powershell
powershell -File tests/e2e/run.ps1
```

## सुरक्षा के नियम

सुरक्षा पहली प्राथमिकता है। agent, लॉगिन या अनुमति का कोड लिखने से पहले `docs/security.md` पढ़ें।

- वेब ऐप और API कभी root पर न चलें। root सिर्फ़ छोटे, अलग agent के पास रहे।
- agent सिर्फ़ तय कमांड माने, हर इनपुट दोबारा जाँचे और हर काम log करे। यूज़र के इनपुट से shell कमांड न बनाएँ।
- हर होस्टिंग account का अपना Linux user और अपना PHP-FPM pool हो।
- ग्राहक को Docker daemon या उसका socket कभी न दें।
- पासवर्ड, key और token कोड, log या Git में न जाएँ।
- installer सिर्फ़ टेस्ट वाली VM या VPS पर चलाएँ, यूज़र के अपने कंप्यूटर पर कभी नहीं।
- इंस्टॉल चलाने के लिए SELinux या firewall बंद न करें।

## भाषा के नियम

- स्क्रीन पर दिखने वाला कोई शब्द कोड में सीधे न लिखें, error संदेश भी नहीं। सब ICU MessageFormat की अनुवाद फ़ाइलों से आए।
- नया संदेश जोड़ें तो हिंदी और अंग्रेज़ी, दोनों में जोड़ें।
- CSS में left/right की जगह logical properties (`margin-inline-start` जैसी) रखें, ताकि अरबी जैसी भाषाएँ बाद में जुड़ सकें।

## लाइसेंस

HestiaCP और 1Panel GPLv3 पर हैं। उनका या किसी और पैनल का कोड यहाँ कॉपी न करें।
