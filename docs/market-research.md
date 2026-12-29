# होस्टिंग पैनल मार्केट रिसर्च

> 29 दिसंबर 2026 की कॉपी। इसमें लिखे सुझाव अभी मंज़ूर नहीं हैं; ताज़ा फ़ैसले `../HANDOFF.md` में देखें।

## निष्कर्ष

**हमारी सबसे मज़बूत जगह: भारत के छोटे और मझोले होस्टिंग प्रोवाइडर्स के लिए hPanel जैसा आसान, white-label पैनल, जिसमें बिलिंग पहले से शामिल हो।** Hostinger का hPanel तेज़ी से बढ़ रहा है, पर वह Hostinger की अपनी सेवाओं का डैशबोर्ड है। बाकी होस्ट्स को वैसा अनुभव देने के लिए पैनल, WHMCS और GST मॉड्यूल अलग-अलग जोड़ने पड़ते हैं।

- **सिर्फ़ "सस्ता cPanel" बनाना काफ़ी नहीं है।** DirectAdmin $29, Webuzo $20 से और Vanta Panel $10 प्रति माह में unlimited accounts दे रहे हैं।
- **सिर्फ़ “AI वाला पैनल” भी काफ़ी नहीं है।** cPanel और Plesk दोनों ने जुलाई-अगस्त 2026 में AI असिस्टेंट और MCP जोड़ दिए।
- **सबसे नज़दीकी प्रतिद्वंद्वी Enhance और AdminBolt हैं।** दोनों आधुनिक हैं, पर उनके देखे गए पेजों पर बिल्ट-इन बिलिंग या GST नहीं मिला।

यह रिसर्च आधिकारिक पेजों, डॉक्यूमेंटेशन, रिव्यू और फ़ोरम पर आधारित है। पैनल्स को खुद इंस्टॉल करके नहीं परखा गया।

## मार्केट और कीमतें

cPanel की प्रति-account फ़ीस बड़े सर्वर पर सबसे महंगी पड़ती है: 1,000 accounts पर $571.99, जबकि DirectAdmin पर $29। नीचे एक सर्वर का मासिक लिस्ट प्राइस है, टैक्स के बिना।

| पैनल | 100 accounts | 300 accounts | 1,000 accounts | कीमत का तरीका |
| --- | --- | --- | --- | --- |
| [cPanel Premier](https://webhosting.today/2026/10/08/plesk-whmcs-and-cpanel-cost-up-to-20-percent-more-in-2027/) | $76.99 | $186.99 | $571.99 | 100 के बाद $0.55 प्रति account |
| [Plesk Web Host](https://webhosting.today/2026/10/08/plesk-whmcs-and-cpanel-cost-up-to-20-percent-more-in-2027/) | $73.99 | $73.99 | $73.99 | फ़्लैट, 1 जनवरी 2027 से |
| [Enhance](https://enhance.com/pricing) | $15 | $45 | $150 | $0.15 प्रति वेबसाइट, सर्वर unlimited |
| [DirectAdmin Standard](https://directadmin.com/pricing.php) | $29 | $29 | $29 | फ़्लैट |
| [Webuzo Business (VPS)](https://webuzo.com/pricing) | $20 | $20 | $20 | फ़्लैट; dedicated पर $25 |
| [Vanta Panel Unlimited](https://vantapanel.com/) | $10 | $10 | $10 | फ़्लैट |

Enhance की गिनती में एक account = एक वेबसाइट मानी गई है। CyberPanel का core, CloudPanel, HestiaCP और self-hosted [Coolify](https://coolify.io/pricing) मुफ़्त हैं। [aaPanel Pro](https://www.aapanel.com/new/pricing.html) $28.80 प्रति माह या $198 प्रति वर्ष है।

**बिलिंग का खर्च अलग है।** 500 clients तक WHMCS 2027 में [$62.99 प्रति माह](https://webhosting.today/2026/10/08/plesk-whmcs-and-cpanel-cost-up-to-20-percent-more-in-2027/) होगा। यानी 300 clients वाला होस्ट cPanel और WHMCS पर कुल लगभग $250 प्रति माह देगा।

**hPanel बढ़ रहा है और Plesk घट रहा है।** W3Techs के अनुसार, जिन साइट्स का पैनल पहचाना गया, उनमें [hPanel 38.6% से 56.3%](https://w3techs.com/technologies/history_overview/web_panel/ms/y) पर पहुँचा और Plesk 55.1% से 38.4% पर आया (जनवरी 2025 से दिसंबर 2026)। इसी सूची में cPanel सिर्फ़ 1.5% है, पर यह शायद बहुत कम गिनती है, क्योंकि Shodan पर [लगभग 15 लाख cPanel सर्वर](https://www.rapid7.com/blog/post/etr-cve-2026-41940-cpanel-whm-authentication-bypass/) दिखते हैं।

## फीचर तुलना

वेबसाइट, डेटाबेस और SSL अब लगभग हर पैनल में हैं। असली फ़र्क multi-server, रीसेलर, email और आधुनिक ऐप्स में है।

| पैनल | किसके लिए | सबसे मज़बूत फीचर | सबसे बड़ी कमी |
| --- | --- | --- | --- |
| [cPanel/WHM v138](https://www.panellicense.com/kb/cpanel-138-release-notes/) | होस्टिंग कंपनियाँ | सबसे बड़ा ecosystem, AI असिस्टेंट, MCP, [Git से Node.js ऐप](https://www.panellicense.com/kb/cpanel-ai-app-hosting-nodejs-setup/) | प्रति-account कीमत; नई सुविधाएँ opt-in Meridian थीम में |
| [Plesk Obsidian](https://plesk.com/blog/plesk-news-announcements/plesk-obsidian-18-0-80/) | होस्ट, एजेंसी, Windows सर्वर | Windows सपोर्ट, WP Toolkit, नियंत्रित MCP | [सालाना कीमत वृद्धि](https://talk.plesk.com/threads/i-see-the-new-inflated-2027-prices-have-arrived.395435/), 10 और 30 domain की सीमा |
| [hPanel](https://www.hostinger.com/support/1583483-comprehensive-guide-of-hpanel/) | Hostinger के ग्राहक | डोमेन, email, बिलिंग, AI और VPS एक जगह | दूसरे होस्ट्स के लिए लाइसेंस नहीं मिला |
| [DirectAdmin](https://directadmin.com/pricing.php) | बजट वाले होस्ट | फ़्लैट कीमत, unlimited accounts | [सादा इंटरफ़ेस, कम extensions](https://hostinginfos.com/blog/best-hosting-control-panel/) |
| [Enhance](https://enhance.com/faqs) | multi-server होस्ट | क्लस्टर, containers, बैकअप और रीसेलर शामिल | सिर्फ़ Ubuntu 24.04; [MCP अभी रोडमैप पर](https://hostingdiscussion.com/news/enhance-co-founder-on-cpanel-migration-and-a-coming-mcp-server/) |
| [Webuzo](https://webuzo.com/compare) | छोटे होस्ट | Softaculous, cPanel को उसी सर्वर पर बदलने का टूल | AI या आधुनिक ऐप्स इसकी तुलना सूची में नहीं |
| [AdminBolt](https://adminbolt.com/roadmap/) | cPanel छोड़ने वाले होस्ट | MCP, [WhatsApp से संचालन](https://adminbolt.com/compare/cpanel/), white-label | मार्च 2026 में ही स्थिर वर्ज़न; Git deploy अभी बन रहा है |
| CyberPanel | WordPress VPS यूज़र | OpenLiteSpeed और LSCache | बार-बार गंभीर सुरक्षा खामियाँ |
| [aaPanel](https://www.ispmanager.com/blog/aapanel-vs-ispmanager-interface-features-cost) | खुद का सर्वर चलाने वाले | Docker और 100+ ऐप | रीसेलर और white-label नहीं |
| [CloudPanel](https://www.ispmanager.com/blog/cloudpanel-vs-ispmanager) | PHP और Node.js डेवलपर | हल्का, तेज़ Nginx stack | email और रीसेलर नहीं |
| [Coolify](https://coolify.io/pricing) | डेवलपर | ऐप, डेटाबेस और one-click deploy | पारंपरिक shared hosting इसका काम नहीं |

aaPanel और CloudPanel की कमियाँ प्रतिद्वंद्वी ispmanager के ब्लॉग से हैं। AdminBolt और Webuzo के फीचर उनके अपने दावे हैं।

## UI/UX विश्लेषण

पुराने पैनल फीचर की सूची दिखाते हैं, जबकि hPanel और cPanel की नई थीम यूज़र के काम के हिसाब से चलती हैं। हमें दूसरा तरीका अपनाना चाहिए।

| पैनल | इंटरफ़ेस का ढाँचा | क्या अच्छा है | क्या खटकता है |
| --- | --- | --- | --- |
| [cPanel](https://www.panellicense.com/kb/cpanel-138-release-notes/) | Jupiter अब भी default; नई Meridian थीम में छह hub | Meridian में काम के हिसाब से समूह | Jupiter पर [लंबी स्क्रॉलिंग और सर्च की शिकायत](https://lowendtalk.com/discussion/180436/cpanel-user-interface-the-jupiter-theme-buggy-and-painful-to-use) (2022) |
| [Plesk](https://talk.plesk.com/threads/i-see-the-new-inflated-2027-prices-have-arrived.395435/) | एक ही इंटरफ़ेस में admin और साइट | यूज़र इसे साफ़ और परिपक्व कहते हैं | शिकायत UI से ज़्यादा कीमत की है |
| [hPanel](https://www.hostinger.com/support/1583483-comprehensive-guide-of-hpanel/) | साइडबार, सर्च, AI इनपुट | होम पर चार प्राथमिक काम, Favourites, [हिंदी समेत 22 भाषाएँ](https://www.hostinger.com/support/1583539-how-to-change-the-hpanel-language-at-hostinger/) | कई अतिरिक्त सेवाएँ और प्रमोशन भी मेन्यू में |
| [Enhance](https://www.trustpilot.com/review/enhance.com?page=2) | छोटा, आधुनिक मेन्यू | “clean and intuitive” | PHP और firewall के कंट्रोल कम |
| [aaPanel](https://www.ispmanager.com/blog/aapanel-vs-ispmanager-interface-features-cost) | सब कुछ एक डैशबोर्ड पर | जल्दी दिख जाता है | भीड़ भरा |
| [CloudPanel](https://www.ispmanager.com/blog/cloudpanel-vs-ispmanager) | बहुत सादा | सीखना आसान | सर्च नहीं, कम contrast |

**हमारे UI के लिए सीख**

- होम पर आइकन की जगह "अब क्या करना है" दिखे: SSL खत्म हो रहा है, email spam में जा रहा है, बैकअप फ़ेल हुआ।
- ग्राहक, रीसेलर और admin के लिए अलग स्क्रीन हों, पर डिज़ाइन एक हो।
- हर गड़बड़ी का कारण आसान भाषा में और एक क्लिक का समाधान मिले।
- हिंदी और दूसरी भारतीय भाषाएँ शुरू से हों। cPanel के डॉक्यूमेंटेशन की [भाषा सूची](https://docs.cpanel.net/cpanel/preferences/change-language) में हिंदी नहीं है।

## मार्केट गैप

पहला गैप हमारी पोज़िशनिंग है। बाकी चार उसे मज़बूत करने वाले फीचर हैं।

| गैप | सबूत | कितना खाली है |
| --- | --- | --- |
| 1. पैनल, बिलिंग और स्टोरफ़्रंट एक साथ, white-label | होस्ट पैनल और WHMCS अलग खरीदते हैं; [भारत में GST के लिए $135.20 का अलग मॉड्यूल](https://marketplace.whmcs.com/product/3603) | ज़्यादा: देखे गए लाइसेंस वाले पैनल्स में यह साथ नहीं मिला |
| 2. email की समस्याओं का अपने-आप निदान | [42% होस्ट्स](https://www.webpros.com/wp-content/uploads/2026/03/Web-Hosting-Trends-Report-2026.pdf) के लिए spam और blacklisting सपोर्ट का सबसे ज़्यादा समय लेते हैं | ज़्यादा: CloudPanel में email ही नहीं है |
| 3. भारत का compliance | सुरक्षा logs एक साल रखने और 72 घंटे में breach बताने के नियम [13 मई 2027](https://blog.ipleaders.in/dpdp-rules-2025-operational-compliance-guide/) से लागू | ज़्यादा: किसी पैनल का तैयार समाधान नहीं मिला |
| 4. भरोसेमंद सुरक्षा | cPanel में [CVSS 9.8 की खामी](https://www.rapid7.com/blog/post/etr-cve-2026-41940-cpanel-whm-authentication-bypass/) (अप्रैल 2026); CyberPanel पर [22,000 सर्वर निशाने पर](https://www.bleepingcomputer.com/news/security/massive-psaux-ransomware-attack-targets-22-000-cyberpanel-instances/?web_view=true) (2024) और [नई RCE](https://gbhackers.com/cyberpanel-pre-auth-rce-flaws/amp/) (2026) | मध्यम: सब दावा करते हैं, साबित करना पड़ेगा |
| 5. PHP होस्टिंग और AI से बने Node.js ऐप एक ही पैनल में | [41% होस्ट्स](https://www.webpros.com/wp-content/uploads/2026/03/Web-Hosting-Trends-Report-2026.pdf) ने SaaS प्लेटफ़ॉर्म पर जाने को ग्राहक खोने का बड़ा कारण बताया | कम हो रहा है: cPanel यह दे चुका है, Enhance और AdminBolt बना रहे हैं |

42% और 41% के आँकड़े WebPros और CloudLinux के 446 होस्ट्स वाले सर्वे से हैं। WebPros ही cPanel और Plesk की मालिक है।

## हमारी पोज़िशनिंग

"हर होस्टिंग कंपनी के लिए अपना hPanel": होस्ट अपना लोगो लगाए, प्लान बनाए और उसी दिन UPI से बिक्री शुरू करे।

मार्केट मैप (दो पैमाने: ग्राहक के लिए आसानी, और दूसरे होस्ट इसे बेच सकें या नहीं) में "आसान और बेचने लायक, दोनों" वाली जगह लगभग खाली है। चित्र मूल दस्तावेज़ में है।

पैनल्स की जगह हमने फीचर और रिव्यू देखकर तय की है, यह मापा हुआ स्कोर नहीं है।

**पहला ग्राहक:** 50 से 1,000 clients वाले भारतीय होस्ट, रीसेलर और वेब एजेंसी।

**पहले वर्ज़न में ये हों**

1. वेबसाइट, डोमेन, DNS, SSL, डेटाबेस, email और बैकअप, हर account के isolation के साथ।
2. ग्राहक, रीसेलर और admin की white-label स्क्रीन, हिंदी और अंग्रेज़ी में।
3. बिल्ट-इन बिलिंग: GST invoice, UPI और अपने-आप suspend या renew।
4. cPanel बैकअप से migration। इसके बिना कोई होस्ट नहीं बदलेगा।
5. email जाँच: SPF, DKIM, DMARC, blacklist और कारण का आसान विवरण।
6. शुरू से API और audit log, ताकि MCP और compliance बाद में आसानी से जुड़ें।
7. WordPress, Docker और ऐप इंस्टॉलर (यूज़र की माँग)।

ये सब v1 तक आते हैं; किस चरण में क्या बनेगा, यह [प्लान](plan.md) में है।

**बाद के लिए छोड़ें:** Windows सर्वर, अपना AI website builder और बड़ा marketplace।

**शुरुआती कीमत का सुझाव:** $15 से $25 प्रति सर्वर, फ़्लैट, बिलिंग शामिल। यह हमारा अनुमान है और इसे ग्राहकों से परखना बाकी है।

## जोखिम और पहली जाँच

सबसे बड़ा जोखिम सुरक्षा है: पैनल के पास सर्वर का root access होता है, इसलिए एक खामी सभी ग्राहकों को डुबो सकती है। लॉन्च से पहले बाहरी security audit ज़रूरी है।

- **कीमत का दबाव:** Vanta Panel $10 पर है, इसलिए हमें पैनल नहीं, पूरा बिज़नेस सिस्टम बेचना होगा।
- **प्रतिद्वंद्वी की रफ़्तार:** AdminBolt के पास white-label, WhatsApp और MCP पहले से हैं। बिलिंग जोड़ते ही वह हमारे बहुत करीब आ जाएगा।
- **अभी अनजान:** भारत में ऐसे कितने होस्ट हैं और वे कितना देंगे, इसका भरोसेमंद आँकड़ा नहीं मिला।

कोड शुरू करने से पहले 10 से 15 भारतीय होस्ट्स और रीसेलर से पूछें कि वे पैनल और बिलिंग पर कितना खर्च करते हैं, और किस वजह से बदलेंगे।
