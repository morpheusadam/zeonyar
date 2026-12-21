(function(){var h=location.hash;var d=document.documentElement;if(/audit=fs/.test(h))d.setAttribute("data-audit-fs","1");if(/audit=rm/.test(h)){d.setAttribute("data-motion","reduce");d.setAttribute("data-transparency","reduce");}})();
setTimeout(function(){
  var out={ovf:[],clip:[],tap:[],con:[],noname:[]};
  var W=innerWidth, H=innerHeight;
  function vis(e){var r=e.getBoundingClientRect();var cs=getComputedStyle(e);return r.width>0&&r.height>0&&cs.visibility!=='hidden'&&cs.display!=='none'&&cs.opacity!=='0';}
  function sel(e){return e.tagName.toLowerCase()+(e.className&&typeof e.className==='string'?'.'+e.className.trim().split(/\s+/).slice(0,2).join('.'):'');}
  function lum(c){var a=c.map(function(v){v/=255;return v<=0.03928?v/12.92:Math.pow((v+0.055)/1.055,2.4);});return 0.2126*a[0]+0.7152*a[1]+0.0722*a[2];}
  function parse(s){var m=s.match(/[\d.]+/g);if(!m)return null;return m.map(Number);}
  function bg(e){while(e){var c=parse(getComputedStyle(e).backgroundColor);if(c&&(c.length<4||c[3]>0.95))return c.slice(0,3);if(c&&c.length==4&&c[3]>0){} e=e.parentElement;}return [255,255,255];}
  var all=document.querySelectorAll('body *');
  for(var i=0;i<all.length;i++){var e=all[i];
    if(!vis(e))continue;var r=e.getBoundingClientRect();var cs=getComputedStyle(e);
    if(e.closest('.wy-sheet:not(.is-open)')||e.closest('.wy-drawer:not(.is-open)'))continue;
    if((r.right>W+1||r.left<-1)&&cs.position!=='fixed'&&!e.closest('[data-scroll-x]')&&!e.closest('.wy-scroll-x')&&out.ovf.length<6){var p=e.parentElement;var ps=p?getComputedStyle(p).overflowX:'';if(ps==='visible'||ps==='')out.ovf.push(sel(e)+' '+Math.round(r.left)+'..'+Math.round(r.right));}
    if(e.scrollWidth>e.clientWidth+2&&cs.overflowX!=='visible'&&cs.overflowX!=='auto'&&cs.overflowX!=='scroll'&&cs.textOverflow!=='ellipsis'&&out.clip.length<6)out.clip.push(sel(e)+' '+e.scrollWidth+'>'+e.clientWidth);
    var tag=e.tagName;
    if((tag==='BUTTON'||tag==='A'||e.getAttribute('role')==='button'||e.getAttribute('role')==='switch'||tag==='INPUT'&&e.type!=='hidden')&&out.tap.length<8){if(r.height<43.5||r.width<43.5){ if(!(tag==='INPUT'&&e.type==='range'))out.tap.push(sel(e)+' '+Math.round(r.width)+'x'+Math.round(r.height));}}
    if((tag==='BUTTON'||tag==='A'||e.getAttribute('role')==='button'||e.getAttribute('role')==='switch')&&out.noname.length<5){var nm=(e.getAttribute('aria-label')||e.textContent||e.getAttribute('title')||'').trim();if(!nm)out.noname.push(sel(e));}
    var own='';for(var j=0;j<e.childNodes.length;j++){if(e.childNodes[j].nodeType===3)own+=e.childNodes[j].textContent;}
    if(own.trim().length>1&&out.con.length<8){var fg=parse(cs.color);if(fg){var b=bg(e);var a=fg.length==4?fg[3]:1;var f=fg.slice(0,3).map(function(v,k){return v*a+b[k]*(1-a);});var l1=lum(f),l2=lum(b);var ratio=(Math.max(l1,l2)+0.05)/(Math.min(l1,l2)+0.05);var fs=parseFloat(cs.fontSize);var need=(fs>=24||(fs>=18.66&&cs.fontWeight>=700))?3:4.5;if(ratio<need)out.con.push(sel(e)+' '+ratio.toFixed(1)+' "'+own.trim().slice(0,14)+'"');}}
  }
  var de=document.documentElement; if(de.scrollWidth>W+1)out.ovf.unshift('DOC scrollW '+de.scrollWidth+'>'+W);
  var pre=document.createElement('pre');pre.id='wyaudit';pre.textContent=JSON.stringify(out);document.body.appendChild(pre);
},900);
