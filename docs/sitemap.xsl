<?xml version="1.0" encoding="UTF-8"?>
<xsl:stylesheet version="1.0"
  xmlns:xsl="http://www.w3.org/1999/XSL/Transform"
  xmlns:sm="http://www.sitemaps.org/schemas/sitemap/0.9"
  xmlns="http://www.w3.org/1999/xhtml">
  <xsl:output method="html" doctype-system="about:legacy-compat" encoding="UTF-8" indent="yes"/>
  <xsl:template match="/">
    <html lang="en">
      <head>
        <meta charset="utf-8"/>
        <meta name="viewport" content="width=device-width, initial-scale=1"/>
        <title>Sitemap — RustBook</title>
        <link rel="icon" type="image/png" sizes="32x32" href="icon-32.png"/>
        <style>
          body{margin:0;background:#141219;color:#e6e0eb;font-family:system-ui,-apple-system,"Segoe UI",Roboto,Ubuntu,sans-serif;line-height:1.55}
          .wrap{max-width:820px;margin:0 auto;padding:48px 22px 64px}
          .brand{display:flex;align-items:center;gap:10px;font-weight:700;font-size:18px;margin-bottom:8px}
          .brand .logo{width:30px;height:30px;border-radius:9px;background:linear-gradient(135deg,#ffb95f,#f36149);display:grid;place-items:center;color:#fff;font-weight:800}
          h1{font-size:28px;margin:14px 0 4px}
          p.sub{color:#bca8a0;margin:0 0 26px}
          table{width:100%;border-collapse:collapse;background:rgba(255,255,255,.05);border:1px solid rgba(255,255,255,.12);border-radius:16px;overflow:hidden}
          th,td{padding:12px 16px;text-align:left;font-size:14.5px;border-bottom:1px solid rgba(255,255,255,.08);vertical-align:top}
          th{color:#a88a84;font-size:12px;letter-spacing:.08em;text-transform:uppercase;background:rgba(255,255,255,.04)}
          tr:last-child td{border-bottom:0}
          a{color:#ffb4a6;text-decoration:none;word-break:break-all}
          a:hover{text-decoration:underline}
          code{font-family:ui-monospace,Menlo,monospace;font-size:12.5px;color:#ffd9c9}
          .fine{color:#a88a84;font-size:12.5px;margin-top:18px}
          .fine a{color:#bca8a0}
        </style>
      </head>
      <body>
        <div class="wrap">
          <div class="brand"><span class="logo">R</span> RustBook</div>
          <h1>Sitemap</h1>
          <p class="sub"><xsl:value-of select="count(sm:urlset/sm:url)"/> URL<xsl:if test="count(sm:urlset/sm:url) != 1">s</xsl:if> — machine-readable copy for search engines at <code><xsl:value-of select="sm:urlset/sm:url[1]/sm:loc"/>sitemap.xml</code>.</p>
          <table>
            <thead>
              <tr><th>URL</th><th>Last modified</th><th>Change frequency</th><th>Priority</th></tr>
            </thead>
            <tbody>
              <xsl:for-each select="sm:urlset/sm:url">
                <tr>
                  <td><a href="{sm:loc}"><xsl:value-of select="sm:loc"/></a></td>
                  <td><xsl:value-of select="sm:lastmod"/></td>
                  <td><xsl:value-of select="sm:changefreq"/></td>
                  <td><xsl:value-of select="sm:priority"/></td>
                </tr>
              </xsl:for-each>
            </tbody>
          </table>
          <p class="fine">This page is generated from <code>sitemap.xml</code> via <code>sitemap.xsl</code>. Search engines read the XML directly — <a href="./">back to RustBook</a>.</p>
        </div>
      </body>
    </html>
  </xsl:template>
</xsl:stylesheet>
