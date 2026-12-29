# अभी की स्थिति (29 दिसंबर 2026)

## बन चुका और जाँचा हुआ

Ubuntu 24.04 और AlmaLinux 10, दोनों के container में 92 में से 92 जाँच पास (`tests/e2e/run.sh`)।

| हिस्सा | क्या चलता है |
| --- | --- |
| लॉगिन | पासवर्ड (Argon2id), 2FA ज़रूरी, एक कोड एक बार, 5 गलत कोशिश पर 15 मिनट रोक |
| साइट | बनाना, रोकना, चालू करना, हटाना; हर साइट का अपना Linux user और PHP-FPM pool |
| डोमेन | साइट में और डोमेन (alias) जोड़ना |
| SSL | self-signed जाँचा हुआ; Let's Encrypt का कोड है पर **जाँचा नहीं** |
| फ़ाइल मैनेजर | देखना, बनाना, बदलना, हटाना; साइट के अपने user से |
| डेटाबेस | MariaDB डेटाबेस और user |
| Cron | साइट के user से तय समय के काम (समय पर चलना जाँचा नहीं) |
| Logs | access और error log |
| Git डिप्लॉय | public https repository से; हर push पर अपने-आप (webhook, GitHub/Gitea/GitLab; असली GitHub से जाँचा नहीं) |
| WordPress | खाली साइट में एक क्लिक इंस्टॉल |
| Backup | साइट की फ़ाइलें और डेटाबेस; रोज़ अपने-आप, पिछले 7; वापस लाना, download |
| Docker | साइट को container image से चलाना (rootless जैसा अलग user namespace, Podman); एक फ़ोल्डर का स्थायी storage |
| Installer | `installer/install.sh`, पैनल `https://SERVER:8443` पर |
| UI | 13 भाषाएँ (Arabic right-to-left), light और dark, 6 रंग, फ़ोन पर भी। अनुवाद AI के हैं, जानकार से जाँच बाकी |

**टेस्ट सर्वर के लिए package:** `powershell -File scripts/release.ps1` से `release/` में बनता है। कदम [install-guide.md](install-guide.md) में हैं।

## अभी नहीं बना

- Email, DNS, WordPress के अलावा दूसरे ऐप का इंस्टॉलर
- सर्वर से बाहर और encrypted backup; app के storage का backup
- Dockerfile या compose से build
- build/test वाले CI कदम, private repository
- कई PHP वर्ज़न, SFTP/FTP, SSH access, resource सीमा, WAF, malware जाँच
- ग्राहक और रीसेलर के account, बिलिंग, WhatsApp अलर्ट, cPanel से import

यह cPanel या Plesk के बराबर नहीं है। यह पहले हिस्से से आगे की एक चलने वाली नींव है।

## असली सर्वर से पहले ज़रूरी

- असली VM पर जाँच। container में systemd, SELinux और firewall **नहीं जाँचे गए**; `systemctl` की जगह टेस्ट वाली script चली।
- Let's Encrypt को असली डोमेन से जाँचना।
- दूसरे AI session से security review, फिर बाहरी audit।
- signed रिलीज़ (installer अभी signature नहीं जाँचता)।

## पता चली कमज़ोरियाँ

- साइट का PHP उसी सर्वर पर पैनल के port 8088 तक पहुँच सकता है। लॉगिन ज़रूरी है, पर वह गलत कोशिशें करके admin को 15 मिनट बाहर रख सकता है।
- Container सर्वर की दूसरी loopback सेवाओं और एक-दूसरे तक पहुँच सकते हैं; network अलग करना बाकी है।
- Webhook के लिए पैनल का port 8443 बाहर से खुला और असली सर्टिफ़िकेट वाला होना चाहिए।
- WordPress का setup पूरा होने तक कोई भी आगंतुक उसे पूरा कर सकता है, इसलिए इंस्टॉल के तुरंत बाद admin बनाएँ।
- Backup उसी सर्वर पर है, इसलिए सर्वर खराब होने पर साथ चला जाएगा।
- Alias डोमेन SSL सर्टिफ़िकेट में शामिल नहीं होते।
- Git डिप्लॉय के बीच साइट कुछ पल अधूरी रह सकती है, और फ़ेल होने पर पुरानी फ़ाइलें अपने-आप नहीं लौटतीं।
- agent अधूरे काम वापस करता है, पर पैनल में job कतार अभी नहीं है।
