# टेस्ट सर्वर पर Panelyn इंस्टॉल करना

यह पहली बार असली सर्वर पर जाँच है। **सिर्फ़ खाली टेस्ट VPS पर चलाएँ, जिस पर कोई असली साइट या डेटा न हो।**

## पहले से तैयार रखें

- Ubuntu 24.04 या AlmaLinux 10 का नया VPS (x86_64, 2 vCPU, 4 GB RAM, 40 GB)
- SSH key से login
- Provider के firewall में port 22, 80, 443, 8443
- एक subdomain, जिसका A record VPS के IP पर हो
- package की दो फ़ाइलें, `release` फ़ोल्डर में

नीचे `SERVER_IP` की जगह अपने VPS का IP लिखें।

## 1. Package सर्वर पर भेजें

अपने कंप्यूटर पर PowerShell में, प्रोजेक्ट फ़ोल्डर से:

```powershell
scp release/panelyn-0.1.0-x86_64.tar.gz release/panelyn-0.1.0-x86_64.tar.gz.sha256 root@SERVER_IP:/root/
```

```powershell
ssh root@SERVER_IP
```

अब आगे के कमांड सर्वर पर चलाएँ।

## 2. जाँचें कि फ़ाइल सही पहुँची

```bash
cd /root && sha256sum -c panelyn-0.1.0-x86_64.tar.gz.sha256
```

`OK` आना चाहिए।

## 3. इंस्टॉल करें

```bash
tar -xzf panelyn-0.1.0-x86_64.tar.gz
```

```bash
sh panelyn/install.sh --from panelyn 2>&1 | tee install.log
```

इसमें कुछ मिनट लगते हैं। अंत में "Installed" लिखा आना चाहिए।

## 4. पहला admin बनाएँ

कम से कम 12 अक्षर का नया पासवर्ड लिखें और Enter दबाएँ। टाइप करते समय कुछ नहीं दिखेगा।

```bash
read -rs P; printf '%s\n' "$P" | sudo -u panelyn /usr/local/bin/panel create-admin admin; unset P
```

## 5. पैनल खोलें

ब्राउज़र में `https://SERVER_IP:8443` खोलें। सर्टिफ़िकेट अपने-आप बना (self-signed) है, इसलिए ब्राउज़र चेतावनी देगा। टेस्ट सर्वर पर आगे बढ़ सकते हैं। Login के बाद Authenticator ऐप में दिखाई गई key जोड़ें और 6 अंकों का कोड लिखें।

## 6. जाँच की सूची

हर बिंदु पर "चला" या "नहीं चला" लिखें।

- [ ] इंस्टॉल बिना error के पूरा हुआ
- [ ] Login और 2FA
- [ ] नई साइट (अपने subdomain से), और `http://subdomain` पर पेज खुला
- [ ] SSL पेज से Let's Encrypt सर्टिफ़िकेट, और `https://subdomain` बिना चेतावनी के खुला
- [ ] फ़ाइल मैनेजर में फ़ाइल बनाई और बदली
- [ ] डेटाबेस बनाया
- [ ] Backup लिया, फ़ाइल बदली, backup वापस लाया
- [ ] नई खाली साइट में WordPress इंस्टॉल, और तुरंत उसका admin बनाया
- [ ] Docker: `nginx:alpine`, port 80
- [ ] Git से public repository डिप्लॉय
- [ ] Cron में `date >> /tmp/cron-test` हर मिनट पर लगाया, और `/tmp/cron-test` फ़ाइल बनी
- [ ] `reboot` के बाद पैनल, साइटें और Docker app अपने-आप चालू हुए

## कुछ न चले तो

```bash
systemctl status panelyn panelyn-agent nginx --no-pager
```

```bash
journalctl -u panelyn -u panelyn-agent -n 100 --no-pager
```

```bash
tail -n 50 /var/log/panelyn-audit.log
```

AlmaLinux पर SELinux ने कुछ रोका हो तो:

```bash
ausearch -m avc -ts recent
```

इनका output और `install.log` भेजें। भेजने से पहले देख लें कि उसमें कोई पासवर्ड या key न हो। **SELinux या firewall बंद न करें**; असली कारण ठीक करेंगे।

## पहले से पता जोखिम

- systemd, SELinux, firewall, reboot और Let's Encrypt अभी तक कभी नहीं जाँचे गए। यहाँ गड़बड़ियाँ निकलना संभव है, ख़ासकर AlmaLinux पर।
- installer अभी package का signature नहीं जाँचता; सिर्फ़ ऊपर वाला checksum है।
- और सीमाएँ [status.md](status.md) में हैं।
