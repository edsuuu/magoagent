// As versões do changelog, pela API de releases do GitHub. Serve às duas línguas, pelo lang da página; as notas
// vêm como foram escritas na release (em português).
(function () {
  var ingles = document.documentElement.lang === "en";
  var texto = ingles
    ? {
      data: "en-US", ultima: "Latest version", previa: "Preview", baixar: "Download ", noGithub: "View on GitHub",
      falhou: "Couldn't load the versions right now. See them all on the ", pagina: "GitHub releases page"
    }
    : {
      data: "pt-BR", ultima: "Última versão", previa: "Prévia", baixar: "Baixar ", noGithub: "Ver no GitHub",
      falhou: "Não deu para carregar as versões agora. Veja todas na ", pagina: "página de releases do GitHub"
    };
  var paginaReleases = "https://github.com/edsuuu/magoagent/releases";
  var versoes = document.getElementById("versoes");

  function elemento(tag, classe, conteudo) {
    var novo = document.createElement(tag);
    if (classe) novo.className = classe;
    if (conteudo != null) novo.textContent = conteudo;
    return novo;
  }

  // Markdown simples das notas, montado com nós do DOM (texto sempre por textContent, nunca innerHTML):
  // títulos (#), listas (- ou *), parágrafos, **negrito**, `código` e [links](https://...).
  // shortcut: sem listas aninhadas, tabelas nem blocos de código; ampliar se as notas passarem a usar.
  function emLinha(destino, linha) {
    var padrao = /\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, inicio = 0, achado;
    while ((achado = padrao.exec(linha))) {
      destino.appendChild(document.createTextNode(linha.slice(inicio, achado.index)));
      if (achado[1] != null) emLinha(destino.appendChild(elemento("strong")), achado[1]);
      else if (achado[2] != null) destino.appendChild(elemento("code", null, achado[2]));
      else {
        var link = elemento("a", null, achado[3]);
        link.href = achado[4];
        link.rel = "noopener";
        destino.appendChild(link);
      }
      inicio = padrao.lastIndex;
    }
    destino.appendChild(document.createTextNode(linha.slice(inicio)));
  }
  function notas(markdown) {
    var caixa = elemento("div", "notas"), lista = null, paragrafo = null;
    if (ingles) caixa.lang = "pt-BR";
    (markdown || "").replace(/\r/g, "").split("\n").forEach(function (linha) {
      var titulo = linha.match(/^\s*#{1,6}\s+(.*)$/), item = linha.match(/^\s*[-*]\s+(.*)$/);
      if (titulo) {
        lista = paragrafo = null;
        emLinha(caixa.appendChild(elemento("h3")), titulo[1]);
      } else if (item) {
        paragrafo = null;
        if (!lista) lista = caixa.appendChild(elemento("ul"));
        emLinha(lista.appendChild(elemento("li")), item[1]);
      } else if (!linha.trim()) {
        lista = paragrafo = null;
      } else if (lista && /^\s+/.test(linha)) {
        emLinha(lista.lastChild, " " + linha.trim());
      } else {
        lista = null;
        if (paragrafo) paragrafo.appendChild(document.createTextNode(" "));
        else paragrafo = caixa.appendChild(elemento("p"));
        emLinha(paragrafo, linha.trim());
      }
    });
    return caixa;
  }

  function rotulo(nome) {
    if (/\.msi$/i.test(nome)) return "Windows (.msi)";
    if (/\.exe$/i.test(nome)) return "Windows (.exe)";
    if (/\.deb$/i.test(nome)) return "Linux (.deb)";
    if (/\.tar\.gz$/i.test(nome)) return "Linux (.tar.gz)";
    if (/\.dmg$/i.test(nome)) return "macOS (.dmg)";
    return nome;
  }
  function versao(release, primeira) {
    var cartao = elemento("article", "cartao versao" + (primeira ? " destaque" : ""));
    var topo = cartao.appendChild(elemento("header"));
    topo.appendChild(elemento("h2", "mao", release.name || release.tag_name));
    if (primeira) topo.appendChild(elemento("span", "etiqueta", texto.ultima));
    if (release.prerelease) topo.appendChild(elemento("span", "etiqueta", texto.previa));
    var data = elemento("time", "suave", new Date(release.published_at).toLocaleDateString(texto.data, { day: "numeric", month: "long", year: "numeric" }));
    data.dateTime = release.published_at;
    topo.appendChild(data);
    cartao.appendChild(notas(release.body));
    var arquivos = (release.assets || []).filter(function (a) { return /\.(msi|exe|deb|dmg)$|\.tar\.gz$/i.test(a.name); });
    if (arquivos.length) {
      var botoes = cartao.appendChild(elemento("div", "arquivos"));
      arquivos.forEach(function (arquivo) {
        var link = elemento("a", primeira ? "botao" : "botao sec", (primeira ? texto.baixar : "") + rotulo(arquivo.name));
        link.href = arquivo.browser_download_url;
        link.title = arquivo.name + " · " + (arquivo.size / 1048576).toFixed(1) + " MB";
        botoes.appendChild(link);
      });
    }
    var noGithub = elemento("a", null, texto.noGithub);
    noGithub.href = release.html_url;
    var rodape = cartao.appendChild(elemento("p", "suave mt"));
    rodape.appendChild(noGithub);
    return cartao;
  }
  function falhou() {
    versoes.textContent = "";
    var aviso = versoes.appendChild(elemento("p", "suave", texto.falhou));
    var link = elemento("a", null, texto.pagina);
    link.href = paginaReleases;
    aviso.appendChild(link);
    aviso.appendChild(document.createTextNode("."));
  }

  fetch("https://api.github.com/repos/edsuuu/magoagent/releases?per_page=30")
    .then(function (resposta) { if (!resposta.ok) throw 0; return resposta.json(); })
    .then(function (lista) {
      lista = lista.filter(function (release) { return !release.draft; });
      if (!lista.length) return falhou();
      versoes.textContent = "";
      lista.forEach(function (release, indice) { versoes.appendChild(versao(release, indice === 0)); });
    })
    .catch(falhou);
})();
