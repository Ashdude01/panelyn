# सुरक्षा

**सुरक्षा पहली प्राथमिकता है** (यूज़र ने 29 दिसंबर 2026 को कहा)। फीचर और सुरक्षा में टकराव हो तो फीचर रुके। नीचे के बचाव और शर्तें Claude का प्रस्ताव हैं।

## हम किससे बचा रहे हैं

| खतरा | बचाव | जाँच |
| --- | --- | --- |
| होस्टिंग ग्राहक root बनने की कोशिश करे | agent सिर्फ़ तय कमांड माने; shell न चलाए; path और symlink जाँचे; account की फ़ाइलों पर काम उसी user के रूप में | गलत इनपुट और symlink वाले टेस्ट, fuzz |
| एक ग्राहक दूसरे का डेटा पढ़े | अलग Linux user, PHP-FPM pool, डेटाबेस user, `/tmp` और cgroup | हर बदलाव पर isolation टेस्ट |
| API में बिना अनुमति पहुँच | हर request पर server पर अनुमति जाँच; default मना | हर role और हर endpoint का टेस्ट |
| पासवर्ड का अंदाज़ा या चोरी | admin पर 2FA ज़रूरी, rate limit, मज़बूत hash (Argon2id), छोटे session | लॉगिन टेस्ट |
| ब्राउज़र के हमले (XSS, CSRF) | कड़ा Content Security Policy, CSRF token, secure cookie | scanner और टेस्ट |
| हमला हुई साइट (जैसे पुराना WordPress plugin) | साइट अपने user तक सीमित; WAF, malware जाँच, अपडेट | जान-बूझकर कमज़ोर साइट से टेस्ट |
| नकली अपडेट या बदला हुआ package | signed रिलीज़; signing key सर्वर से बाहर और offline; dependency के वर्ज़न तय | installer signature के बिना रुके |
| पैनल ही हमले में चला जाए | agent हर इनपुट दोबारा जाँचे; audit log सर्वर से बाहर भेजा जाए | penetration टेस्ट |
| बैकअप चोरी या ransomware | encrypted बैकअप; सर्वर से बाहर ऐसी कॉपी जिसे सर्वर मिटा न सके | restore टेस्ट |

## कोड के नियम

- agent के हर नए कमांड पर threat model लिखें।
- कोड AI लिखेगा, इसलिए जिस session ने लिखा, review उससे अलग AI session करे। यह बाहरी इंसानी audit की जगह नहीं लेता।
- Rust में `unsafe` बंद रखें (`#![forbid(unsafe_code)]`); `cargo audit` और `cargo deny` हर बदलाव पर चलें।
- हर कमांड का इनपुट schema से जाँचा जाए।
- हर बदलाव पर अपने-आप: static analysis, dependency की कमज़ोरी जाँच और secret scan।
- पासवर्ड, key और token log में न जाएँ।
- इंस्टॉल के लिए SELinux या firewall बंद न हो।

## रिलीज़ कब रुकेगी

- कोई critical या high कमज़ोरी खुली हो।
- isolation या अनुमति का कोई टेस्ट फ़ेल हो।
- रिलीज़ signed न हो।
- बीटा से पहले: बाहरी penetration टेस्ट (पहला), agent पर ख़ास ध्यान के साथ।
- v1 से पहले: पूरा बाहरी security audit।

## लॉन्च के बाद

- कमज़ोरी बताने का तय तरीका (`security.txt` और email)।
- ज़रूरी patch का लक्ष्य: critical 48 घंटे में, high 7 दिन में।
- घटना होने पर क्या करना है, इसका लिखा हुआ क्रम, जिसमें ग्राहकों को सूचना भी हो।

कोई भी पैनल पूरी तरह सुरक्षित होने का दावा नहीं कर सकता। लक्ष्य यह है कि एक खामी से पूरा सर्वर हाथ से न जाए, और हमला जल्दी पकड़ा जाए।
