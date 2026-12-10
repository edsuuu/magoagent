// Os arquivos da última versão, pela API de releases do GitHub. Serve às duas línguas, pelo lang da página.
(function () {
  var texto = document.documentElement.lang === "en"
    ? { releases: "See the releases on GitHub", ultima: "Latest version: ", escolha: ". Choose your system.", baixar: "Download ", instalador: "Download installer ", copiar: "Copy" }
    : { releases: "Ver as releases no GitHub", ultima: "Última versão: ", escolha: ". Escolha o seu sistema.", baixar: "Baixar ", instalador: "Baixar instalador ", copiar: "Copiar" };
  var paginaReleases = "https://github.com/edsuuu/magoagent/releases";
  var win = document.getElementById("win"), deb = document.getElementById("deb"), tar = document.getElementById("tar");

  function botao(rotulo, url, secundario) {
    var link = document.createElement("a");
    link.className = "botao" + (secundario ? " sec" : "");
    link.href = url;
    link.textContent = rotulo;
    return link;
  }
  function semVersao(destino) {
    destino.appendChild(botao(texto.releases, paginaReleases, true));
  }

  fetch("https://api.github.com/repos/edsuuu/magoagent/releases/latest")
    .then(function (resposta) { if (!resposta.ok) throw 0; return resposta.json(); })
    .then(function (release) {
      var arquivos = release.assets || [];
      function acha(extensao) { return arquivos.filter(function (a) { return a.name.endsWith(extensao); })[0]; }
      var msi = acha(".msi"), exe = acha(".exe"), pacote = acha(".deb"), compactado = acha(".tar.gz");
      document.getElementById("versao").textContent = texto.ultima + release.tag_name + texto.escolha;
      if (msi) win.appendChild(botao(texto.instalador + "(.msi)", msi.browser_download_url));
      if (exe) win.appendChild(botao(texto.instalador + "(.exe)", exe.browser_download_url, !!msi));
      if (!msi && !exe) semVersao(win);
      if (pacote) {
        deb.appendChild(botao(texto.baixar + pacote.name, pacote.browser_download_url, true));
        var bloco = document.createElement("div");
        bloco.className = "comando mt";
        var comando = document.createElement("pre");
        comando.textContent = "sudo apt install ./" + pacote.name;
        var copiar = document.createElement("button");
        copiar.className = "copiar";
        copiar.type = "button";
        copiar.textContent = texto.copiar;
        bloco.appendChild(comando);
        bloco.appendChild(copiar);
        deb.appendChild(bloco);
        window.ligaCopiar(bloco);
      } else semVersao(deb);
      if (compactado) tar.appendChild(botao(texto.baixar + compactado.name, compactado.browser_download_url, true));
      else semVersao(tar);
    })
    .catch(function () { semVersao(win); semVersao(deb); semVersao(tar); });
})();
