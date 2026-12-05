var YM=Object.defineProperty;var WM=(o,e,i)=>e in o?YM(o,e,{enumerable:!0,configurable:!0,writable:!0,value:i}):o[e]=i;var kc=(o,e,i)=>WM(o,typeof e!="symbol"?e+"":e,i);(function(){const e=document.createElement("link").relList;if(e&&e.supports&&e.supports("modulepreload"))return;for(const l of document.querySelectorAll('link[rel="modulepreload"]'))s(l);new MutationObserver(l=>{for(const f of l)if(f.type==="childList")for(const h of f.addedNodes)h.tagName==="LINK"&&h.rel==="modulepreload"&&s(h)}).observe(document,{childList:!0,subtree:!0});function i(l){const f={};return l.integrity&&(f.integrity=l.integrity),l.referrerPolicy&&(f.referrerPolicy=l.referrerPolicy),l.crossOrigin==="use-credentials"?f.credentials="include":l.crossOrigin==="anonymous"?f.credentials="omit":f.credentials="same-origin",f}function s(l){if(l.ep)return;l.ep=!0;const f=i(l);fetch(l.href,f)}})();function wx(o){return o&&o.__esModule&&Object.prototype.hasOwnProperty.call(o,"default")?o.default:o}var rd={exports:{}},il={};/**
 * @license React
 * react-jsx-runtime.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */var av;function jM(){if(av)return il;av=1;var o=Symbol.for("react.transitional.element"),e=Symbol.for("react.fragment");function i(s,l,f){var h=null;if(f!==void 0&&(h=""+f),l.key!==void 0&&(h=""+l.key),"key"in l){f={};for(var d in l)d!=="key"&&(f[d]=l[d])}else f=l;return l=f.ref,{$$typeof:o,type:s,key:h,ref:l!==void 0?l:null,props:f}}return il.Fragment=e,il.jsx=i,il.jsxs=i,il}var rv;function ZM(){return rv||(rv=1,rd.exports=jM()),rd.exports}var _t=ZM(),sd={exports:{}},re={};/**
 * @license React
 * react.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */var sv;function KM(){if(sv)return re;sv=1;var o=Symbol.for("react.transitional.element"),e=Symbol.for("react.portal"),i=Symbol.for("react.fragment"),s=Symbol.for("react.strict_mode"),l=Symbol.for("react.profiler"),f=Symbol.for("react.consumer"),h=Symbol.for("react.context"),d=Symbol.for("react.forward_ref"),p=Symbol.for("react.suspense"),_=Symbol.for("react.memo"),v=Symbol.for("react.lazy"),g=Symbol.for("react.activity"),S=Symbol.for("react.view_transition"),M=Symbol.iterator;function b(A){return A===null||typeof A!="object"?null:(A=M&&A[M]||A["@@iterator"],typeof A=="function"?A:null)}var C={isMounted:function(){return!1},enqueueForceUpdate:function(){},enqueueReplaceState:function(){},enqueueSetState:function(){}},y=Object.assign,x={};function z(A,H,tt){this.props=A,this.context=H,this.refs=x,this.updater=tt||C}z.prototype.isReactComponent={},z.prototype.setState=function(A,H){if(typeof A!="object"&&typeof A!="function"&&A!=null)throw Error("takes an object of state variables to update or a function which returns an object of state variables.");this.updater.enqueueSetState(this,A,H,"setState")},z.prototype.forceUpdate=function(A){this.updater.enqueueForceUpdate(this,A,"forceUpdate")};function P(){}P.prototype=z.prototype;function U(A,H,tt){this.props=A,this.context=H,this.refs=x,this.updater=tt||C}var nt=U.prototype=new P;nt.constructor=U,y(nt,z.prototype),nt.isPureReactComponent=!0;var G=Array.isArray;function O(){}var F={H:null,A:null,T:null,S:null},D=Object.prototype.hasOwnProperty;function w(A,H,tt){var at=tt.ref;return{$$typeof:o,type:A,key:H,ref:at!==void 0?at:null,props:tt}}function B(A,H){return w(A.type,H,A.props)}function ut(A){return typeof A=="object"&&A!==null&&A.$$typeof===o}function ct(A){var H={"=":"=0",":":"=2"};return"$"+A.replace(/[=:]/g,function(tt){return H[tt]})}var gt=/\/+/g;function st(A,H){return typeof A=="object"&&A!==null&&A.key!=null?ct(""+A.key):H.toString(36)}function q(A){switch(A.status){case"fulfilled":return A.value;case"rejected":throw A.reason;default:switch(typeof A.status=="string"?A.then(O,O):(A.status="pending",A.then(function(H){A.status==="pending"&&(A.status="fulfilled",A.value=H)},function(H){A.status==="pending"&&(A.status="rejected",A.reason=H)})),A.status){case"fulfilled":return A.value;case"rejected":throw A.reason}}throw A}function it(A,H,tt,at,Mt){var Ct=typeof A;(Ct==="undefined"||Ct==="boolean")&&(A=null);var Ut=!1;if(A===null)Ut=!0;else switch(Ct){case"bigint":case"string":case"number":Ut=!0;break;case"object":switch(A.$$typeof){case o:case e:Ut=!0;break;case v:return Ut=A._init,it(Ut(A._payload),H,tt,at,Mt)}}if(Ut)return Mt=Mt(A),Ut=at===""?"."+st(A,0):at,G(Mt)?(tt="",Ut!=null&&(tt=Ut.replace(gt,"$&/")+"/"),it(Mt,H,tt,"",function(pe){return pe})):Mt!=null&&(ut(Mt)&&(Mt=B(Mt,tt+(Mt.key==null||A&&A.key===Mt.key?"":(""+Mt.key).replace(gt,"$&/")+"/")+Ut)),H.push(Mt)),1;Ut=0;var Et=at===""?".":at+":";if(G(A))for(var At=0;At<A.length;At++)at=A[At],Ct=Et+st(at,At),Ut+=it(at,H,tt,Ct,Mt);else if(At=b(A),typeof At=="function")for(A=At.call(A),At=0;!(at=A.next()).done;)at=at.value,Ct=Et+st(at,At++),Ut+=it(at,H,tt,Ct,Mt);else if(Ct==="object"){if(typeof A.then=="function")return it(q(A),H,tt,at,Mt);throw H=String(A),Error("Objects are not valid as a React child (found: "+(H==="[object Object]"?"object with keys {"+Object.keys(A).join(", ")+"}":H)+"). If you meant to render a collection of children, use an array instead.")}return Ut}function j(A,H,tt){if(A==null)return A;var at=[],Mt=0;return it(A,at,"","",function(Ct){return H.call(tt,Ct,Mt++)}),at}function St(A){if(A._status===-1){var H=A._result,tt=H();tt.then(function(at){(A._status===0||A._status===-1)&&(A._status=1,A._result=at,tt.status===void 0&&(tt.status="fulfilled",tt.value=at))},function(at){(A._status===0||A._status===-1)&&(A._status=2,A._result=at,tt.status===void 0&&(tt.status="rejected",tt.reason=at))}),A._status===-1&&(A._status=0,A._result=tt)}if(A._status===1)return A._result.default;throw A._result}var yt=typeof reportError=="function"?reportError:function(A){if(typeof window=="object"&&typeof window.ErrorEvent=="function"){var H=new window.ErrorEvent("error",{bubbles:!0,cancelable:!0,message:typeof A=="object"&&A!==null&&typeof A.message=="string"?String(A.message):String(A),error:A});if(!window.dispatchEvent(H))return}else if(typeof process=="object"&&typeof process.emit=="function"){process.emit("uncaughtException",A);return}console.error(A)};function Gt(A){var H=F.T,tt={};tt.types=H!==null?H.types:null,F.T=tt;try{var at=A(),Mt=F.S;Mt!==null&&Mt(tt,at),typeof at=="object"&&at!==null&&typeof at.then=="function"&&at.then(O,yt)}catch(Ct){yt(Ct)}finally{H!==null&&tt.types!==null&&(H.types=tt.types),F.T=H}}function ne(A){var H=F.T;if(H!==null){var tt=H.types;tt===null?H.types=[A]:tt.indexOf(A)===-1&&tt.push(A)}else Gt(ne.bind(null,A))}var Dt={map:j,forEach:function(A,H,tt){j(A,function(){H.apply(this,arguments)},tt)},count:function(A){var H=0;return j(A,function(){H++}),H},toArray:function(A){return j(A,function(H){return H})||[]},only:function(A){if(!ut(A))throw Error("React.Children.only expected to receive a single React element child.");return A}};return re.Activity=g,re.Children=Dt,re.Component=z,re.Fragment=i,re.Profiler=l,re.PureComponent=U,re.StrictMode=s,re.Suspense=p,re.ViewTransition=S,re.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE=F,re.__COMPILER_RUNTIME={__proto__:null,c:function(A){return F.H.useMemoCache(A)}},re.addTransitionType=ne,re.cache=function(A){return function(){return A.apply(null,arguments)}},re.cacheSignal=function(){return null},re.cloneElement=function(A,H,tt){if(A==null)throw Error("The argument must be a React element, but you passed "+A+".");var at=y({},A.props),Mt=A.key;if(H!=null)for(Ct in H.key!==void 0&&(Mt=""+H.key),H)!D.call(H,Ct)||Ct==="key"||Ct==="__self"||Ct==="__source"||Ct==="ref"&&H.ref===void 0||(at[Ct]=H[Ct]);var Ct=arguments.length-2;if(Ct===1)at.children=tt;else if(1<Ct){for(var Ut=Array(Ct),Et=0;Et<Ct;Et++)Ut[Et]=arguments[Et+2];at.children=Ut}return w(A.type,Mt,at)},re.createContext=function(A){return A={$$typeof:h,_currentValue:A,_currentValue2:A,_threadCount:0,Provider:null,Consumer:null},A.Provider=A,A.Consumer={$$typeof:f,_context:A},A},re.createElement=function(A,H,tt){var at,Mt={},Ct=null;if(H!=null)for(at in H.key!==void 0&&(Ct=""+H.key),H)D.call(H,at)&&at!=="key"&&at!=="__self"&&at!=="__source"&&(Mt[at]=H[at]);var Ut=arguments.length-2;if(Ut===1)Mt.children=tt;else if(1<Ut){for(var Et=Array(Ut),At=0;At<Ut;At++)Et[At]=arguments[At+2];Mt.children=Et}if(A&&A.defaultProps)for(at in Ut=A.defaultProps,Ut)Mt[at]===void 0&&(Mt[at]=Ut[at]);return w(A,Ct,Mt)},re.createRef=function(){return{current:null}},re.forwardRef=function(A){return{$$typeof:d,render:A}},re.isValidElement=ut,re.lazy=function(A){return{$$typeof:v,_payload:{_status:-1,_result:A},_init:St}},re.memo=function(A,H){return{$$typeof:_,type:A,compare:H===void 0?null:H}},re.startTransition=Gt,re.unstable_useCacheRefresh=function(){return F.H.useCacheRefresh()},re.use=function(A){return F.H.use(A)},re.useActionState=function(A,H,tt){return F.H.useActionState(A,H,tt)},re.useCallback=function(A,H){return F.H.useCallback(A,H)},re.useContext=function(A){return F.H.useContext(A)},re.useDebugValue=function(){},re.useDeferredValue=function(A,H){return F.H.useDeferredValue(A,H)},re.useEffect=function(A,H){return F.H.useEffect(A,H)},re.useEffectEvent=function(A){return F.H.useEffectEvent(A)},re.useId=function(){return F.H.useId()},re.useImperativeHandle=function(A,H,tt){return F.H.useImperativeHandle(A,H,tt)},re.useInsertionEffect=function(A,H){return F.H.useInsertionEffect(A,H)},re.useLayoutEffect=function(A,H){return F.H.useLayoutEffect(A,H)},re.useMemo=function(A,H){return F.H.useMemo(A,H)},re.useOptimistic=function(A,H){return F.H.useOptimistic(A,H)},re.useReducer=function(A,H,tt){return F.H.useReducer(A,H,tt)},re.useRef=function(A){return F.H.useRef(A)},re.useState=function(A){return F.H.useState(A)},re.useSyncExternalStore=function(A,H,tt){return F.H.useSyncExternalStore(A,H,tt)},re.useTransition=function(){return F.H.useTransition()},re.version="19.3.1",re}var ov;function Ip(){return ov||(ov=1,sd.exports=KM()),sd.exports}var Ze=Ip();const gu=wx(Ze);var od={exports:{}},al={},ld={exports:{}},cd={};/**
 * @license React
 * scheduler.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */var lv;function QM(){return lv||(lv=1,(function(o){function e(q,it){var j=q.length;q.push(it);t:for(;0<j;){var St=j-1>>>1,yt=q[St];if(0<l(yt,it))q[St]=it,q[j]=yt,j=St;else break t}}function i(q){return q.length===0?null:q[0]}function s(q){if(q.length===0)return null;var it=q[0],j=q.pop();if(j!==it){q[0]=j;t:for(var St=0,yt=q.length,Gt=yt>>>1;St<Gt;){var ne=2*(St+1)-1,Dt=q[ne],A=ne+1,H=q[A];if(0>l(Dt,j))A<yt&&0>l(H,Dt)?(q[St]=H,q[A]=j,St=A):(q[St]=Dt,q[ne]=j,St=ne);else if(A<yt&&0>l(H,j))q[St]=H,q[A]=j,St=A;else break t}}return it}function l(q,it){var j=q.sortIndex-it.sortIndex;return j!==0?j:q.id-it.id}if(o.unstable_now=void 0,typeof performance=="object"&&typeof performance.now=="function"){var f=performance;o.unstable_now=function(){return f.now()}}else{var h=Date,d=h.now();o.unstable_now=function(){return h.now()-d}}var p=[],_=[],v=1,g=null,S=3,M=!1,b=!1,C=!1,y=!1,x=typeof setTimeout=="function"?setTimeout:null,z=typeof clearTimeout=="function"?clearTimeout:null,P=typeof setImmediate<"u"?setImmediate:null;function U(q){for(var it=i(_);it!==null;){if(it.callback===null)s(_);else if(it.startTime<=q)s(_),it.sortIndex=it.expirationTime,e(p,it);else break;it=i(_)}}function nt(q){if(C=!1,U(q),!b)if(i(p)!==null)b=!0,G||(G=!0,ut());else{var it=i(_);it!==null&&st(nt,it.startTime-q)}}var G=!1,O=-1,F=5,D=-1;function w(){return y?!0:!(o.unstable_now()-D<F)}function B(){if(y=!1,G){var q=o.unstable_now();D=q;var it=!0;try{t:{b=!1,C&&(C=!1,z(O),O=-1),M=!0;var j=S;try{e:{for(U(q),g=i(p);g!==null&&!(g.expirationTime>q&&w());){var St=g.callback;if(typeof St=="function"){g.callback=null,S=g.priorityLevel;var yt=St(g.expirationTime<=q);if(q=o.unstable_now(),typeof yt=="function"){g.callback=yt,U(q),it=!0;break e}g===i(p)&&s(p),U(q)}else s(p);g=i(p)}if(g!==null)it=!0;else{var Gt=i(_);Gt!==null&&st(nt,Gt.startTime-q),it=!1}}break t}finally{g=null,S=j,M=!1}it=void 0}}finally{it?ut():G=!1}}}var ut;if(typeof P=="function")ut=function(){P(B)};else if(typeof MessageChannel<"u"){var ct=new MessageChannel,gt=ct.port2;ct.port1.onmessage=B,ut=function(){gt.postMessage(null)}}else ut=function(){x(B,0)};function st(q,it){O=x(function(){q(o.unstable_now())},it)}o.unstable_IdlePriority=5,o.unstable_ImmediatePriority=1,o.unstable_LowPriority=4,o.unstable_NormalPriority=3,o.unstable_Profiling=null,o.unstable_UserBlockingPriority=2,o.unstable_cancelCallback=function(q){q.callback=null},o.unstable_forceFrameRate=function(q){0>q||125<q?console.error("forceFrameRate takes a positive int between 0 and 125, forcing frame rates higher than 125 fps is not supported"):F=0<q?Math.floor(1e3/q):5},o.unstable_getCurrentPriorityLevel=function(){return S},o.unstable_next=function(q){switch(S){case 1:case 2:case 3:var it=3;break;default:it=S}var j=S;S=it;try{return q()}finally{S=j}},o.unstable_requestPaint=function(){y=!0},o.unstable_runWithPriority=function(q,it){switch(q){case 1:case 2:case 3:case 4:case 5:break;default:q=3}var j=S;S=q;try{return it()}finally{S=j}},o.unstable_scheduleCallback=function(q,it,j){var St=o.unstable_now();switch(typeof j=="object"&&j!==null?(j=j.delay,j=typeof j=="number"&&0<j?St+j:St):j=St,q){case 1:var yt=-1;break;case 2:yt=250;break;case 5:yt=1073741823;break;case 4:yt=1e4;break;default:yt=5e3}return yt=j+yt,q={id:v++,callback:it,priorityLevel:q,startTime:j,expirationTime:yt,sortIndex:-1},j>St?(q.sortIndex=j,e(_,q),i(p)===null&&q===i(_)&&(C?(z(O),O=-1):C=!0,st(nt,j-St))):(q.sortIndex=yt,e(p,q),b||M||(b=!0,G||(G=!0,ut()))),q},o.unstable_shouldYield=w,o.unstable_wrapCallback=function(q){var it=S;return function(){var j=S;S=it;try{return q.apply(this,arguments)}finally{S=j}}}})(cd)),cd}var cv;function JM(){return cv||(cv=1,ld.exports=QM()),ld.exports}var ud={exports:{}},En={};/**
 * @license React
 * react-dom.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */var uv;function $M(){if(uv)return En;uv=1;var o=Ip();function e(v){var g="https://react.dev/errors/"+v;if(1<arguments.length){g+="?args[]="+encodeURIComponent(arguments[1]);for(var S=2;S<arguments.length;S++)g+="&args[]="+encodeURIComponent(arguments[S])}return"Minified React error #"+v+"; visit "+g+" for the full message or use the non-minified dev environment for full errors and additional helpful warnings."}function i(){}var s={d:{f:i,r:function(){throw Error(e(522))},D:i,C:i,L:i,m:i,X:i,S:i,M:i},p:0,findDOMNode:null},l=Symbol.for("react.portal"),f=Symbol.for("react.recoverable"),h=Symbol.for("react.optimistic_key");function d(v,g,S){var M=3<arguments.length&&arguments[3]!==void 0?arguments[3]:null;return{$$typeof:l,key:M==null?null:M===h?h:""+M,children:v,containerInfo:g,implementation:S}}var p=o.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE;function _(v,g){if(v==="font")return"";if(typeof g=="string")return g==="use-credentials"?g:""}return En.__DOM_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE=s,En.browser=function(v){return{$$typeof:f,_reason:v}},En.createPortal=function(v,g){var S=2<arguments.length&&arguments[2]!==void 0?arguments[2]:null;if(!g||g.nodeType!==1&&g.nodeType!==9&&g.nodeType!==11)throw Error(e(299));return d(v,g,null,S)},En.flushSync=function(v){var g=p.T,S=s.p;try{if(p.T=null,s.p=2,v)return v()}finally{p.T=g,s.p=S,s.d.f()}},En.preconnect=function(v,g){typeof v=="string"&&(g?(g=g.crossOrigin,g=typeof g=="string"?g==="use-credentials"?g:"":void 0):g=null,s.d.C(v,g))},En.prefetchDNS=function(v){typeof v=="string"&&s.d.D(v)},En.preinit=function(v,g){if(typeof v=="string"&&g&&typeof g.as=="string"){var S=g.as,M=_(S,g.crossOrigin),b=typeof g.integrity=="string"?g.integrity:void 0,C=typeof g.fetchPriority=="string"?g.fetchPriority:void 0;S==="style"?s.d.S(v,typeof g.precedence=="string"?g.precedence:void 0,{crossOrigin:M,integrity:b,fetchPriority:C}):S==="script"&&s.d.X(v,{crossOrigin:M,integrity:b,fetchPriority:C,nonce:typeof g.nonce=="string"?g.nonce:void 0})}},En.preinitModule=function(v,g){if(typeof v=="string")if(typeof g=="object"&&g!==null){if(g.as==null||g.as==="script"){var S=_(g.as,g.crossOrigin);s.d.M(v,{crossOrigin:S,integrity:typeof g.integrity=="string"?g.integrity:void 0,nonce:typeof g.nonce=="string"?g.nonce:void 0,fetchPriority:typeof g.fetchPriority=="string"?g.fetchPriority:void 0})}}else g==null&&s.d.M(v)},En.preload=function(v,g){if(typeof v=="string"&&typeof g=="object"&&g!==null&&typeof g.as=="string"){var S=g.as,M=_(S,g.crossOrigin);s.d.L(v,S,{crossOrigin:M,integrity:typeof g.integrity=="string"?g.integrity:void 0,nonce:typeof g.nonce=="string"?g.nonce:void 0,type:typeof g.type=="string"?g.type:void 0,fetchPriority:typeof g.fetchPriority=="string"?g.fetchPriority:void 0,referrerPolicy:typeof g.referrerPolicy=="string"?g.referrerPolicy:void 0,imageSrcSet:typeof g.imageSrcSet=="string"?g.imageSrcSet:void 0,imageSizes:typeof g.imageSizes=="string"?g.imageSizes:void 0,media:typeof g.media=="string"?g.media:void 0})}},En.preloadModule=function(v,g){if(typeof v=="string")if(g){var S=_(g.as,g.crossOrigin);s.d.m(v,{as:typeof g.as=="string"&&g.as!=="script"?g.as:void 0,crossOrigin:S,integrity:typeof g.integrity=="string"?g.integrity:void 0,nonce:typeof g.nonce=="string"?g.nonce:void 0,fetchPriority:typeof g.fetchPriority=="string"?g.fetchPriority:void 0})}else s.d.m(v)},En.requestFormReset=function(v){s.d.r(v)},En.unstable_batchedUpdates=function(v,g){return v(g)},En.useFormState=function(v,g,S){return p.H.useFormState(v,g,S)},En.useFormStatus=function(){return p.H.useHostTransitionStatus()},En.version="19.3.1",En}var fv;function tE(){if(fv)return ud.exports;fv=1;function o(){if(!(typeof __REACT_DEVTOOLS_GLOBAL_HOOK__>"u"||typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE!="function"))try{__REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE(o)}catch(e){console.error(e)}}return o(),ud.exports=$M(),ud.exports}/**
 * @license React
 * react-dom-client.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */var hv;function eE(){if(hv)return al;hv=1;var o=JM(),e=Ip(),i=tE();function s(t){var n="https://react.dev/errors/"+t;if(1<arguments.length){n+="?args[]="+encodeURIComponent(arguments[1]);for(var a=2;a<arguments.length;a++)n+="&args[]="+encodeURIComponent(arguments[a])}return"Minified React error #"+t+"; visit "+n+" for the full message or use the non-minified dev environment for full errors and additional helpful warnings."}function l(t){return!(!t||t.nodeType!==1&&t.nodeType!==9&&t.nodeType!==11)}function f(t){for(var n=t,a=n;a&&!a.alternate;)n=a,(n.flags&4098)!==0&&(t=n.return),a=n.return;for(;n.return;)n=n.return;return n.tag===3?t:null}function h(t){if(t.tag===13){var n=t.memoizedState;if(n===null&&(t=t.alternate,t!==null&&(n=t.memoizedState)),n!==null)return n.dehydrated}return null}function d(t){if(t.tag===31){var n=t.memoizedState;if(n===null&&(t=t.alternate,t!==null&&(n=t.memoizedState)),n!==null)return n.dehydrated}return null}function p(t){if(f(t)!==t)throw Error(s(188))}function _(t){var n=t.alternate;if(!n){if(n=f(t),n===null)throw Error(s(188));return n!==t?null:t}for(var a=t,r=n;;){var c=a.return;if(c===null)break;var u=c.alternate;if(u===null){if(r=c.return,r!==null){a=r;continue}break}if(c.child===u.child){for(u=c.child;u;){if(u===a)return p(c),t;if(u===r)return p(c),n;u=u.sibling}throw Error(s(188))}if(a.return!==r.return)a=c,r=u;else{for(var m=!1,E=c.child;E;){if(E===a){m=!0,a=c,r=u;break}if(E===r){m=!0,r=c,a=u;break}E=E.sibling}if(!m){for(E=u.child;E;){if(E===a){m=!0,a=u,r=c;break}if(E===r){m=!0,r=u,a=c;break}E=E.sibling}if(!m)throw Error(s(189))}}if(a.alternate!==r)throw Error(s(190))}if(a.tag!==3)throw Error(s(188));return a.stateNode.current===a?t:n}function v(t){var n=t.tag;if(n===5||n===26||n===27||n===6)return t;for(t=t.child;t!==null;){if(n=v(t),n!==null)return n;t=t.sibling}return null}function g(t,n,a,r,c,u){for(;t!==null;){if((t.tag===5||t.tag===27||t.tag===6)&&a(t,r,c,u)||(t.tag!==22||t.memoizedState===null)&&(n||t.tag!==5&&t.tag!==27)&&g(t.child,n,a,r,c,u))return!0;t=t.sibling}return!1}function S(t){for(t=t.return;t!==null;){if(t.tag===3||t.tag===5||t.tag===27)return t;t=t.return}return null}function M(t){var n=!1;for(t=t.return;t!==null&&(t.tag===4&&(n=!0),!(t.tag===3||t.tag===5||t.tag===27));)t=t.return;return n}function b(t){var n=[null,null],a=S(t);return a===null||C(n,t,a.child,{foundSelf:!1}),n}function C(t,n,a,r){for(;a!==null;){if(a===n)r.foundSelf=!0;else if(a.tag===5||a.tag===27||a.tag===6){if(r.foundSelf)return t[1]=a,!0;t[0]=a}else if((a.tag!==22||a.memoizedState===null)&&C(t,n,a.child,r))return!0;a=a.sibling}return!1}function y(t){switch(t.tag){case 5:case 27:case 6:return t.stateNode;case 3:return t.stateNode.containerInfo;default:throw Error(s(559))}}var x=null,z=null;function P(t,n,a){return t===a?!0:t===n?(x=t,!0):!1}function U(t,n,a){return t===a?(z=t,!1):t===n?(z!==null&&(x=t),!0):!1}function nt(t){if(t===null)return null;do t=t===null?null:t.return;while(t&&t.tag!==5&&t.tag!==27&&t.tag!==3);return t||null}function G(t,n,a){for(var r=0,c=t;c;c=a(c))r++;c=0;for(var u=n;u;u=a(u))c++;for(;0<r-c;)t=a(t),r--;for(;0<c-r;)n=a(n),c--;for(;r--;){if(t===n||n!==null&&t===n.alternate)return t;t=a(t),n=a(n)}return null}var O=Object.assign,F=Symbol.for("react.element"),D=Symbol.for("react.transitional.element"),w=Symbol.for("react.portal"),B=Symbol.for("react.fragment"),ut=Symbol.for("react.strict_mode"),ct=Symbol.for("react.profiler"),gt=Symbol.for("react.consumer"),st=Symbol.for("react.context"),q=Symbol.for("react.forward_ref"),it=Symbol.for("react.suspense"),j=Symbol.for("react.suspense_list"),St=Symbol.for("react.memo"),yt=Symbol.for("react.lazy"),Gt=Symbol.for("react.activity"),ne=Symbol.for("react.legacy_hidden"),Dt=Symbol.for("react.memo_cache_sentinel"),A=Symbol.for("react.view_transition"),H=Symbol.for("react.recoverable"),tt=Symbol.iterator;function at(t){return t===null||typeof t!="object"?null:(t=tt&&t[tt]||t["@@iterator"],typeof t=="function"?t:null)}var Mt=Symbol.for("react.client.reference");function Ct(t){if(t==null)return null;if(typeof t=="function")return t.$$typeof===Mt?null:t.displayName||t.name||null;if(typeof t=="string")return t;switch(t){case B:return"Fragment";case ct:return"Profiler";case ut:return"StrictMode";case it:return"Suspense";case j:return"SuspenseList";case Gt:return"Activity";case A:return"ViewTransition"}if(typeof t=="object")switch(t.$$typeof){case w:return"Portal";case st:return t.displayName||"Context";case gt:return(t._context.displayName||"Context")+".Consumer";case q:var n=t.render;return t=t.displayName,t||(t=n.displayName||n.name||"",t=t!==""?"ForwardRef("+t+")":"ForwardRef"),t;case St:return n=t.displayName||null,n!==null?n:Ct(t.type)||"Memo";case yt:n=t._payload,t=t._init;try{return Ct(t(n))}catch{}}return null}var Ut=Array.isArray,Et=e.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE,At=i.__DOM_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE,pe={pending:!1,data:null,method:null,action:null},X=[],$e=-1;function ae(t){return{current:t}}function Jt(t){0>$e||(t.current=X[$e],X[$e]=null,$e--)}function Rt(t,n){$e++,X[$e]=t.current,t.current=n}var he=ae(null),Vt=ae(null),N=ae(null),T=ae(null);function J(t,n){switch(Rt(N,n),Rt(Vt,t),Rt(he,null),n.nodeType){case 9:case 11:t=(t=n.documentElement)&&(t=t.namespaceURI)?d_(t):0;break;default:if(t=n.tagName,n=n.namespaceURI)n=d_(n),t=p_(n,t);else switch(t){case"svg":t=1;break;case"math":t=2;break;default:t=0}}Jt(he),Rt(he,t)}function pt(){Jt(he),Jt(Vt),Jt(N)}function xt(t){var n=t.memoizedState;n!==null&&(Os._currentValue=n.memoizedState,Rt(T,t)),n=he.current;var a=p_(n,t.type);n!==a&&(Rt(Vt,t),Rt(he,a))}function mt(t){Vt.current===t&&(Jt(he),Jt(Vt)),T.current===t&&(Jt(T),Os._currentValue=pe)}var Zt,Lt;function It(t){if(Zt===void 0)try{throw Error()}catch(a){var n=a.stack.trim().match(/\n( *(at )?)/);Zt=n&&n[1]||"",Lt=-1<a.stack.indexOf(`
    at`)?" (<anonymous>)":-1<a.stack.indexOf("@")?"@unknown:0:0":""}return`
`+Zt+t+Lt}var ve=!1;function Tt(t,n){if(!t||ve)return"";ve=!0;var a=Error.prepareStackTrace;Error.prepareStackTrace=void 0;try{var r={DetermineComponentFrameRoot:function(){try{if(n){var dt=function(){throw Error()};if(Object.defineProperty(dt.prototype,"props",{set:function(){throw Error()}}),typeof Reflect=="object"&&Reflect.construct){try{Reflect.construct(dt,[])}catch(wt){var k=wt}Reflect.construct(t,[],dt)}else{try{dt.call()}catch(wt){k=wt}dt=!1;try{var $=Object.getOwnPropertyDescriptor(t.prototype,"props");Object.defineProperty(t.prototype,"props",{configurable:!0,set:function(){throw Error()}}),dt=!0,new t}finally{dt&&($!==void 0?Object.defineProperty(t.prototype,"props",$):delete t.prototype.props)}}}else{try{throw Error()}catch(wt){k=wt}(dt=t())&&typeof dt.catch=="function"&&dt.catch(function(){})}}catch(wt){if(wt&&k&&typeof wt.stack=="string")return[wt.stack,k.stack]}return[null,null]}};r.DetermineComponentFrameRoot.displayName="DetermineComponentFrameRoot";var c=Object.getOwnPropertyDescriptor(r.DetermineComponentFrameRoot,"name");c&&c.configurable&&Object.defineProperty(r.DetermineComponentFrameRoot,"name",{value:"DetermineComponentFrameRoot"});var u=r.DetermineComponentFrameRoot(),m=u[0],E=u[1];if(m&&E){var L=m.split(`
`),W=E.split(`
`);for(c=r=0;r<L.length&&!L[r].includes("DetermineComponentFrameRoot");)r++;for(;c<W.length&&!W[c].includes("DetermineComponentFrameRoot");)c++;if(r===L.length||c===W.length)for(r=L.length-1,c=W.length-1;1<=r&&0<=c&&L[r]!==W[c];)c--;for(;1<=r&&0<=c;r--,c--)if(L[r]!==W[c]){if(r!==1||c!==1)do if(r--,c--,0>c||L[r]!==W[c]){var et=`
`+L[r].replace(" at new "," at ");return t.displayName&&et.includes("<anonymous>")&&(et=et.replace("<anonymous>",t.displayName)),et}while(1<=r&&0<=c);break}}}finally{ve=!1,Error.prepareStackTrace=a}return(a=t?t.displayName||t.name:"")?It(a):""}function Xt(t,n){switch(t.tag){case 26:case 27:case 5:return It(t.type);case 16:return It("Lazy");case 13:return t.child!==n&&n!==null?It("Suspense Fallback"):It("Suspense");case 19:return It("SuspenseList");case 0:case 15:return Tt(t.type,!1);case 11:return Tt(t.type.render,!1);case 1:return Tt(t.type,!0);case 31:return It("Activity");case 30:return It("ViewTransition");default:return""}}function te(t){try{var n="",a=null;do n+=Xt(t,a),a=t,t=t.return;while(t);return n}catch(r){return`
Error generating stack: `+r.message+`
`+r.stack}}var ie=Object.prototype.hasOwnProperty,kt=o.unstable_scheduleCallback,_e=o.unstable_cancelCallback,le=o.unstable_shouldYield,Ie=o.unstable_requestPaint,V=o.unstable_now,Ot=o.unstable_getCurrentPriorityLevel,ft=o.unstable_ImmediatePriority,vt=o.unstable_UserBlockingPriority,Pt=o.unstable_NormalPriority,Ft=o.unstable_LowPriority,se=o.unstable_IdlePriority,qe=o.log,hn=o.unstable_setDisableYieldValue,Te=null,Xe=null;function dn(t){if(typeof qe=="function"&&hn(t),Xe&&typeof Xe.setStrictMode=="function")try{Xe.setStrictMode(Te,t)}catch{}}var bn=Math.clz32?Math.clz32:fo,Sl=Math.log,Ki=Math.LN2;function fo(t){return t>>>=0,t===0?32:31-(Sl(t)/Ki|0)|0}var pr=256,mr=262144,Qi=4194304;function Pi(t){var n=t&42;if(n!==0)return n;switch(t&-t){case 1:return 1;case 2:return 2;case 4:return 4;case 8:return 8;case 16:return 16;case 32:return 32;case 64:return 64;case 128:return 128;case 256:case 512:case 1024:case 2048:case 4096:case 8192:case 16384:case 32768:case 65536:case 131072:return t&-t;case 262144:case 524288:case 1048576:case 2097152:return t&3932160;case 4194304:case 8388608:case 16777216:case 33554432:return t&62914560;case 67108864:return 67108864;case 134217728:return 134217728;case 268435456:return 268435456;case 536870912:return 536870912;case 1073741824:return 0;default:return t}}function Ji(t,n,a){var r=t.pendingLanes;if(r===0)return 0;var c=0,u=t.suspendedLanes,m=t.pingedLanes;t=t.warmLanes;var E=r&134217727;return E!==0?(r=E&~u,r!==0?c=Pi(r):(m&=E,m!==0?c=Pi(m):a||(a=E&~t,a!==0&&(c=Pi(a))))):(E=r&~u,E!==0?c=Pi(E):m!==0?c=Pi(m):a||(a=r&~t,a!==0&&(c=Pi(a)))),c===0?0:n!==0&&n!==c&&(n&u)===0&&(u=c&-c,a=n&-n,u>=a||u===32&&(a&4194048)!==0)?n:c}function ba(t,n){return(t.pendingLanes&~(t.suspendedLanes&~t.pingedLanes)&n)===0}function ho(t,n){(n&8)!==0&&(n|=n&32);var a=t.entangledLanes;if(a!==0)for(t=t.entanglements,a&=n;0<a;){var r=31-bn(a),c=1<<r;n|=t[r],a&=~c}return n}function Lu(t,n){switch(t){case 1:case 2:case 4:case 8:case 64:return n+250;case 16:case 32:case 128:case 256:case 512:case 1024:case 2048:case 4096:case 8192:case 16384:case 32768:case 65536:case 131072:case 262144:case 524288:case 1048576:case 2097152:return n+5e3;case 4194304:case 8388608:case 16777216:case 33554432:return-1;case 67108864:case 134217728:case 268435456:case 536870912:case 1073741824:return-1;default:return-1}}function yl(){var t=Qi;return Qi<<=1,(Qi&62914560)===0&&(Qi=4194304),t}function po(t){for(var n=[],a=0;31>a;a++)n.push(t);return n}function R(t,n){t.pendingLanes|=n,n!==268435456&&(t.suspendedLanes=0,t.pingedLanes=0,t.warmLanes=0)}function Z(t,n,a,r,c,u){var m=t.pendingLanes;t.pendingLanes=a,t.suspendedLanes=0,t.pingedLanes=0,t.warmLanes=0,t.expiredLanes&=a,t.entangledLanes&=a,t.errorRecoveryDisabledLanes&=a,t.shellSuspendCounter=0;var E=t.entanglements,L=t.expirationTimes,W=t.hiddenUpdates;for(a=m&~a;0<a;){var et=31-bn(a),dt=1<<et;E[et]=0,L[et]=-1;var k=W[et];if(k!==null)for(W[et]=null,et=0;et<k.length;et++){var $=k[et];$!==null&&($.lane&=-536870913)}a&=~dt}r!==0&&ot(t,r,0),u!==0&&c===0&&t.tag!==0&&(t.suspendedLanes|=u&~(m&~n))}function ot(t,n,a){t.pendingLanes|=n,t.suspendedLanes&=~n;var r=31-bn(n);t.entangledLanes|=n,t.entanglements[r]=t.entanglements[r]|1073741824|a&261930}function lt(t,n){var a=t.entangledLanes|=n;for(t=t.entanglements;a;){var r=31-bn(a),c=1<<r;c&n|t[r]&n&&(t[r]|=n),a&=~c}}function K(t,n){var a=n&-n;return a=(a&42)!==0?1:bt(a),(a&(t.suspendedLanes|n))!==0?0:a}function bt(t){switch(t){case 2:t=1;break;case 8:t=4;break;case 32:t=16;break;case 256:case 512:case 1024:case 2048:case 4096:case 8192:case 16384:case 32768:case 65536:case 131072:case 262144:case 524288:case 1048576:case 2097152:case 4194304:case 8388608:case 16777216:case 33554432:t=128;break;case 268435456:t=134217728;break;default:t=0}return t}function zt(t){return t&=-t,2<t?8<t?(t&134217727)!==0?32:268435456:8:2}function Wt(){var t=At.p;return t!==0?t:(t=window.event,t===void 0?32:Q_(t.type))}function jt(t,n){var a=At.p;try{return At.p=t,n()}finally{At.p=a}}var $t=Math.random().toString(36).slice(2),Kt="__reactFiber$"+$t,Bt="__reactProps$"+$t,me="__reactContainer$"+$t,Le="__reactEvents$"+$t,He="__reactListeners$"+$t,An="__reactHandles$"+$t,Re="__reactResources$"+$t,Yt="__reactMarker$"+$t,Bn="__reactLoad$"+$t;function be(t){delete t[Kt],delete t[Bt],delete t[He],delete t[An]}function on(t){var n;if(n=t[Kt])return n;for(var a=t.parentNode;a;){if(n=a[me]||a[Kt]){if(a=n.alternate,n.child!==null||a!==null&&a.child!==null)for(t=U_(t);t!==null;){if(a=t[Kt])return a;t=U_(t)}return n}t=a,a=t.parentNode}return null}function Zn(t){if(t=t[Kt]||t[me]){var n=t.tag;if(n===5||n===6||n===13||n===31||n===26||n===27||n===3)return t}return null}function ln(t){var n=t.tag;if(n===5||n===26||n===27||n===6)return t.stateNode;throw Error(s(33))}function li(t){var n=t[Re];return n||(n=t[Re]={hoistableStyles:new Map,hoistableScripts:new Map}),n}function oe(t){t[Yt]=!0}function Kn(t){t[Bn]=void 0}var Aa=new Set,Un={};function Rn(t,n){Nn(t,n),Nn(t+"Capture",n)}function Nn(t,n){for(Un[t]=n,t=0;t<n.length;t++)Aa.add(n[t])}var Ml=RegExp("^[:A-Z_a-z\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u02FF\\u0370-\\u037D\\u037F-\\u1FFF\\u200C-\\u200D\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD][:A-Z_a-z\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u02FF\\u0370-\\u037D\\u037F-\\u1FFF\\u200C-\\u200D\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD\\-.0-9\\u00B7\\u0300-\\u036F\\u203F-\\u2040]*$"),Qp={},Jp={};function fS(t){return ie.call(Jp,t)?!0:ie.call(Qp,t)?!1:Ml.test(t)?Jp[t]=!0:(Qp[t]=!0,!1)}var we=!1;function $p(){var t=we;return we=!1,t}function El(t,n,a){if(fS(n))if(a===null)t.removeAttribute(n);else{switch(typeof a){case"undefined":case"function":case"symbol":t.removeAttribute(n);return;case"boolean":var r=n.toLowerCase().slice(0,5);if(r!=="data-"&&r!=="aria-"){t.removeAttribute(n);return}}t.setAttribute(n,a)}}function Tl(t,n,a){if(a===null)t.removeAttribute(n);else{switch(typeof a){case"undefined":case"function":case"symbol":case"boolean":t.removeAttribute(n);return}t.setAttribute(n,a)}}function $i(t,n,a,r){if(r===null)t.removeAttribute(a);else{switch(typeof r){case"undefined":case"function":case"symbol":case"boolean":t.removeAttribute(a);return}t.setAttributeNS(n,a,r)}}function Qn(t){switch(typeof t){case"bigint":case"boolean":case"number":case"string":case"undefined":return t;case"object":return t;default:return""}}function tm(t){var n=t.type;return(t=t.nodeName)&&t.toLowerCase()==="input"&&(n==="checkbox"||n==="radio")}function hS(t,n,a){var r=Object.getOwnPropertyDescriptor(t.constructor.prototype,n);if(!t.hasOwnProperty(n)&&typeof r<"u"&&typeof r.get=="function"&&typeof r.set=="function"){var c=r.get,u=r.set;return Object.defineProperty(t,n,{configurable:!0,get:function(){return c.call(this)},set:function(m){a=""+m,u.call(this,m)}}),Object.defineProperty(t,n,{enumerable:r.enumerable}),{getValue:function(){return a},setValue:function(m){a=""+m},stopTracking:function(){t._valueTracker=null,delete t[n]}}}}function Ou(t){if(!t._valueTracker){var n=tm(t)?"checked":"value";t._valueTracker=hS(t,n,""+t[n])}}function em(t){if(!t)return!1;var n=t._valueTracker;if(!n)return!0;var a=n.getValue(),r="";return t&&(r=tm(t)?t.checked?"true":"false":t.value),t=r,t!==a?(n.setValue(t),!0):!1}var dS=/[\n"\\]/g;function ci(t){return t.replace(dS,function(n){return"\\"+n.charCodeAt(0).toString(16)+" "})}function Pu(t,n,a,r,c,u,m,E){t.name="",m!=null&&typeof m!="function"&&typeof m!="symbol"&&typeof m!="boolean"?t.type=m:t.removeAttribute("type"),n!=null?m==="number"?(n===0&&t.value===""||t.value!=n)&&(t.value=""+Qn(n)):t.value!==""+Qn(n)&&(t.value=""+Qn(n)):m!=="submit"&&m!=="reset"||t.removeAttribute("value"),n!=null?m==="number"&&t.value==n?zu(t,Qn(t.value)):zu(t,Qn(n)):a!=null?zu(t,Qn(a)):r!=null&&t.removeAttribute("value"),c==null&&u!=null&&(t.defaultChecked=!!u),c!=null&&(t.checked=c&&typeof c!="function"&&typeof c!="symbol"),E!=null&&typeof E!="function"&&typeof E!="symbol"&&typeof E!="boolean"?t.name=""+Qn(E):t.removeAttribute("name")}function nm(t,n,a,r,c,u,m,E){if(u!=null&&typeof u!="function"&&typeof u!="symbol"&&typeof u!="boolean"&&(t.type=u),n!=null||a!=null){if(!(u!=="submit"&&u!=="reset"||n!=null)){Ou(t);return}a=a!=null?""+Qn(a):"",n=n!=null?""+Qn(n):a,E||n===t.value||(t.value=n),t.defaultValue=n}r=r??c,r=typeof r!="function"&&typeof r!="symbol"&&!!r,t.checked=E?t.checked:!!r,t.defaultChecked=!!r,m!=null&&typeof m!="function"&&typeof m!="symbol"&&typeof m!="boolean"&&(t.name=m),Ou(t)}function zu(t,n){t.defaultValue!==""+n&&(t.defaultValue=""+n)}function Jr(t,n,a,r){if(t=t.options,n){n={};for(var c=0;c<a.length;c++)n["$"+a[c]]=!0;for(a=0;a<t.length;a++)c=n.hasOwnProperty("$"+t[a].value),t[a].selected!==c&&(t[a].selected=c),c&&r&&(t[a].defaultSelected=!0)}else{for(a=""+Qn(a),n=null,c=0;c<t.length;c++){if(t[c].value===a){t[c].selected=!0,r&&(t[c].defaultSelected=!0);return}n!==null||t[c].disabled||(n=t[c])}n!==null&&(n.selected=!0)}}function im(t,n,a){if(n!=null&&(n=""+Qn(n),n!==t.value&&(t.value=n),a==null)){t.defaultValue!==n&&(t.defaultValue=n);return}t.defaultValue=a!=null?""+Qn(a):""}function am(t,n,a,r){if(n==null){if(r!=null){if(a!=null)throw Error(s(92));if(Ut(r)){if(1<r.length)throw Error(s(93));r=r[0]}a=r}a==null&&(a=""),n=a}a=Qn(n),t.defaultValue=a,r=t.textContent,r===a&&r!==""&&r!==null&&(t.value=r),Ou(t)}function $r(t,n){if(n){var a=t.firstChild;if(a&&a===t.lastChild&&a.nodeType===3){a.nodeValue=n;return}}t.textContent=n}var pS=new Set("animationIterationCount aspectRatio borderImageOutset borderImageSlice borderImageWidth boxFlex boxFlexGroup boxOrdinalGroup columnCount columns flex flexGrow flexPositive flexShrink flexNegative flexOrder gridArea gridRow gridRowEnd gridRowSpan gridRowStart gridColumn gridColumnEnd gridColumnSpan gridColumnStart fontWeight lineClamp lineHeight opacity order orphans scale tabSize widows zIndex zoom fillOpacity floodOpacity stopOpacity strokeDasharray strokeDashoffset strokeMiterlimit strokeOpacity strokeWidth MozAnimationIterationCount MozBoxFlex MozBoxFlexGroup MozLineClamp msAnimationIterationCount msFlex msZoom msFlexGrow msFlexNegative msFlexOrder msFlexPositive msFlexShrink msGridColumn msGridColumnSpan msGridRow msGridRowSpan WebkitAnimationIterationCount WebkitBoxFlex WebKitBoxFlexGroup WebkitBoxOrdinalGroup WebkitColumnCount WebkitColumns WebkitFlex WebkitFlexGrow WebkitFlexPositive WebkitFlexShrink WebkitLineClamp".split(" "));function rm(t,n,a){var r=n.indexOf("--")===0;a==null||typeof a=="boolean"||a===""?r?t.setProperty(n,""):n==="float"?t.cssFloat="":t[n]="":r?t.setProperty(n,a):typeof a!="number"||a===0||pS.has(n)?n==="float"?t.cssFloat=a:t[n]=(""+a).trim():t[n]=a+"px"}function sm(t,n,a){if(n!=null&&typeof n!="object")throw Error(s(62));if(t=t.style,a!=null){for(var r in a)!a.hasOwnProperty(r)||n!=null&&n.hasOwnProperty(r)||(r.indexOf("--")===0?t.setProperty(r,""):r==="float"?t.cssFloat="":t[r]="",we=!0);for(var c in n)r=n[c],n.hasOwnProperty(c)&&a[c]!==r&&(rm(t,c,r),we=!0)}else for(var u in n)n.hasOwnProperty(u)&&rm(t,u,n[u])}function Iu(t){if(t.indexOf("-")===-1)return!1;switch(t){case"annotation-xml":case"color-profile":case"font-face":case"font-face-src":case"font-face-uri":case"font-face-format":case"font-face-name":case"missing-glyph":return!1;default:return!0}}var mS=new Map([["acceptCharset","accept-charset"],["htmlFor","for"],["httpEquiv","http-equiv"],["crossOrigin","crossorigin"],["accentHeight","accent-height"],["alignmentBaseline","alignment-baseline"],["arabicForm","arabic-form"],["baselineShift","baseline-shift"],["capHeight","cap-height"],["clipPath","clip-path"],["clipRule","clip-rule"],["colorInterpolation","color-interpolation"],["colorInterpolationFilters","color-interpolation-filters"],["colorProfile","color-profile"],["colorRendering","color-rendering"],["dominantBaseline","dominant-baseline"],["enableBackground","enable-background"],["fillOpacity","fill-opacity"],["fillRule","fill-rule"],["floodColor","flood-color"],["floodOpacity","flood-opacity"],["fontFamily","font-family"],["fontSize","font-size"],["fontSizeAdjust","font-size-adjust"],["fontStretch","font-stretch"],["fontStyle","font-style"],["fontVariant","font-variant"],["fontWeight","font-weight"],["glyphName","glyph-name"],["glyphOrientationHorizontal","glyph-orientation-horizontal"],["glyphOrientationVertical","glyph-orientation-vertical"],["horizAdvX","horiz-adv-x"],["horizOriginX","horiz-origin-x"],["imageRendering","image-rendering"],["letterSpacing","letter-spacing"],["lightingColor","lighting-color"],["markerEnd","marker-end"],["markerMid","marker-mid"],["markerStart","marker-start"],["maskType","mask-type"],["overlinePosition","overline-position"],["overlineThickness","overline-thickness"],["paintOrder","paint-order"],["panose-1","panose-1"],["pointerEvents","pointer-events"],["renderingIntent","rendering-intent"],["shapeRendering","shape-rendering"],["stopColor","stop-color"],["stopOpacity","stop-opacity"],["strikethroughPosition","strikethrough-position"],["strikethroughThickness","strikethrough-thickness"],["strokeDasharray","stroke-dasharray"],["strokeDashoffset","stroke-dashoffset"],["strokeLinecap","stroke-linecap"],["strokeLinejoin","stroke-linejoin"],["strokeMiterlimit","stroke-miterlimit"],["strokeOpacity","stroke-opacity"],["strokeWidth","stroke-width"],["textAnchor","text-anchor"],["textDecoration","text-decoration"],["textRendering","text-rendering"],["transformOrigin","transform-origin"],["underlinePosition","underline-position"],["underlineThickness","underline-thickness"],["unicodeBidi","unicode-bidi"],["unicodeRange","unicode-range"],["unitsPerEm","units-per-em"],["vAlphabetic","v-alphabetic"],["vHanging","v-hanging"],["vIdeographic","v-ideographic"],["vMathematical","v-mathematical"],["vectorEffect","vector-effect"],["vertAdvY","vert-adv-y"],["vertOriginX","vert-origin-x"],["vertOriginY","vert-origin-y"],["wordSpacing","word-spacing"],["writingMode","writing-mode"],["xmlnsXlink","xmlns:xlink"],["xHeight","x-height"]]),gS=/^[\u0000-\u001F ]*j[\r\n\t]*a[\r\n\t]*v[\r\n\t]*a[\r\n\t]*s[\r\n\t]*c[\r\n\t]*r[\r\n\t]*i[\r\n\t]*p[\r\n\t]*t[\r\n\t]*:/i;function bl(t){return gS.test(""+t)?"javascript:throw new Error('React has blocked a javascript: URL as a security precaution.')":t}function zi(){}var Bu=null;function Fu(t){return t=t.target||t.srcElement||window,t.correspondingUseElement&&(t=t.correspondingUseElement),t.nodeType===3?t.parentNode:t}var ts=null,es=null;function om(t){var n=Zn(t);if(n&&(t=n.stateNode)){var a=t[Bt]||null;t:switch(t=n.stateNode,n.type){case"input":if(Pu(t,a.value,a.defaultValue,a.defaultValue,a.checked,a.defaultChecked,a.type,a.name),n=a.name,a.type==="radio"&&n!=null){for(a=t;a.parentNode;)a=a.parentNode;for(a=a.querySelectorAll('input[name="'+ci(""+n)+'"][type="radio"]'),n=0;n<a.length;n++){var r=a[n];if(r!==t&&r.form===t.form){var c=r[Bt]||null;if(!c)throw Error(s(90));Pu(r,c.value,c.defaultValue,c.defaultValue,c.checked,c.defaultChecked,c.type,c.name)}}for(n=0;n<a.length;n++)r=a[n],r.form===t.form&&em(r)}break t;case"textarea":im(t,a.value,a.defaultValue);break t;case"select":n=a.value,n!=null&&Jr(t,!!a.multiple,n,!1)}}}var Hu=!1;function lm(t,n,a){if(Hu)return t(n,a);Hu=!0;try{var r=t(n);return r}finally{if(Hu=!1,(ts!==null||es!==null)&&(bc(),ts&&(n=ts,t=es,es=ts=null,om(n),t)))for(n=0;n<t.length;n++)om(t[n])}}function mo(t,n){var a=t.stateNode;if(a===null)return null;var r=a[Bt]||null;if(r===null)return null;a=r[n];t:switch(n){case"onClick":case"onClickCapture":case"onDoubleClick":case"onDoubleClickCapture":case"onMouseDown":case"onMouseDownCapture":case"onMouseMove":case"onMouseMoveCapture":case"onMouseUp":case"onMouseUpCapture":case"onMouseEnter":(r=!r.disabled)||(t=t.type,r=!(t==="button"||t==="input"||t==="select"||t==="textarea")),t=!r;break t;default:t=!1}if(t)return null;if(a&&typeof a!="function")throw Error(s(231,n,typeof a));return a}var ta=!(typeof window>"u"||typeof window.document>"u"||typeof window.document.createElement>"u"),Gu=!1;if(ta)try{var go={};Object.defineProperty(go,"passive",{get:function(){Gu=!0}}),window.addEventListener("test",go,go),window.removeEventListener("test",go,go)}catch{Gu=!1}var Ra=null,Vu=null,Al=null;function cm(){if(Al)return Al;var t,n=Vu,a=n.length,r,c="value"in Ra?Ra.value:Ra.textContent,u=c.length;for(t=0;t<a&&n[t]===c[t];t++);var m=a-t;for(r=1;r<=m&&n[a-r]===c[u-r];r++);return Al=c.slice(t,1<r?1-r:void 0)}function Rl(t){var n=t.keyCode;return"charCode"in t?(t=t.charCode,t===0&&n===13&&(t=13)):t=n,t===10&&(t=13),32<=t||t===13?t:0}function Cl(){return!0}function um(){return!1}function Ln(t){function n(a,r,c,u,m){this._reactName=a,this._targetInst=c,this.type=r,this.nativeEvent=u,this.target=m,this.currentTarget=null;for(var E in t)t.hasOwnProperty(E)&&(a=t[E],this[E]=a?a(u):u[E]);return this.isDefaultPrevented=(u.defaultPrevented!=null?u.defaultPrevented:u.returnValue===!1)?Cl:um,this.isPropagationStopped=um,this}return O(n.prototype,{preventDefault:function(){this.defaultPrevented=!0;var a=this.nativeEvent;a&&(a.preventDefault?a.preventDefault():typeof a.returnValue!="unknown"&&(a.returnValue=!1),this.isDefaultPrevented=Cl)},stopPropagation:function(){var a=this.nativeEvent;a&&(a.stopPropagation?a.stopPropagation():typeof a.cancelBubble!="unknown"&&(a.cancelBubble=!0),this.isPropagationStopped=Cl)},persist:function(){},isPersistent:Cl}),n}var Ca={eventPhase:0,bubbles:0,cancelable:0,timeStamp:function(t){return t.timeStamp||Date.now()},defaultPrevented:0,isTrusted:0},wl=Ln(Ca),_o=O({},Ca,{view:0,detail:0}),_S=Ln(_o),ku,Xu,vo,Dl=O({},_o,{screenX:0,screenY:0,clientX:0,clientY:0,pageX:0,pageY:0,ctrlKey:0,shiftKey:0,altKey:0,metaKey:0,getModifierState:Yu,button:0,buttons:0,relatedTarget:function(t){return t.relatedTarget===void 0?t.fromElement===t.srcElement?t.toElement:t.fromElement:t.relatedTarget},movementX:function(t){return"movementX"in t?t.movementX:(t!==vo&&(vo&&t.type==="mousemove"?(ku=t.screenX-vo.screenX,Xu=t.screenY-vo.screenY):Xu=ku=0,vo=t),ku)},movementY:function(t){return"movementY"in t?t.movementY:Xu}}),fm=Ln(Dl),vS=O({},Dl,{dataTransfer:0}),xS=Ln(vS),SS=O({},_o,{relatedTarget:0}),qu=Ln(SS),yS=O({},Ca,{animationName:0,elapsedTime:0,pseudoElement:0}),MS=Ln(yS),ES=O({},Ca,{clipboardData:function(t){return"clipboardData"in t?t.clipboardData:window.clipboardData}}),TS=Ln(ES),bS=O({},Ca,{data:0}),hm=Ln(bS),AS={Esc:"Escape",Spacebar:" ",Left:"ArrowLeft",Up:"ArrowUp",Right:"ArrowRight",Down:"ArrowDown",Del:"Delete",Win:"OS",Menu:"ContextMenu",Apps:"ContextMenu",Scroll:"ScrollLock",MozPrintableKey:"Unidentified"},RS={8:"Backspace",9:"Tab",12:"Clear",13:"Enter",16:"Shift",17:"Control",18:"Alt",19:"Pause",20:"CapsLock",27:"Escape",32:" ",33:"PageUp",34:"PageDown",35:"End",36:"Home",37:"ArrowLeft",38:"ArrowUp",39:"ArrowRight",40:"ArrowDown",45:"Insert",46:"Delete",112:"F1",113:"F2",114:"F3",115:"F4",116:"F5",117:"F6",118:"F7",119:"F8",120:"F9",121:"F10",122:"F11",123:"F12",144:"NumLock",145:"ScrollLock",224:"Meta"},CS={Alt:"altKey",Control:"ctrlKey",Meta:"metaKey",Shift:"shiftKey"};function wS(t){var n=this.nativeEvent;return n.getModifierState?n.getModifierState(t):(t=CS[t])?!!n[t]:!1}function Yu(){return wS}var DS=O({},_o,{key:function(t){if(t.key){var n=AS[t.key]||t.key;if(n!=="Unidentified")return n}return t.type==="keypress"?(t=Rl(t),t===13?"Enter":String.fromCharCode(t)):t.type==="keydown"||t.type==="keyup"?RS[t.keyCode]||"Unidentified":""},code:0,location:0,ctrlKey:0,shiftKey:0,altKey:0,metaKey:0,repeat:0,locale:0,getModifierState:Yu,charCode:function(t){return t.type==="keypress"?Rl(t):0},keyCode:function(t){return t.type==="keydown"||t.type==="keyup"?t.keyCode:0},which:function(t){return t.type==="keypress"?Rl(t):t.type==="keydown"||t.type==="keyup"?t.keyCode:0}}),US=Ln(DS),NS=O({},Dl,{pointerId:0,width:0,height:0,pressure:0,tangentialPressure:0,tiltX:0,tiltY:0,twist:0,pointerType:0,isPrimary:0}),dm=Ln(NS),LS=O({},Ca,{submitter:0}),OS=Ln(LS),PS=O({},_o,{touches:0,targetTouches:0,changedTouches:0,altKey:0,metaKey:0,ctrlKey:0,shiftKey:0,getModifierState:Yu}),zS=Ln(PS),IS=O({},Ca,{propertyName:0,elapsedTime:0,pseudoElement:0}),BS=Ln(IS),FS=O({},Dl,{deltaX:function(t){return"deltaX"in t?t.deltaX:"wheelDeltaX"in t?-t.wheelDeltaX:0},deltaY:function(t){return"deltaY"in t?t.deltaY:"wheelDeltaY"in t?-t.wheelDeltaY:"wheelDelta"in t?-t.wheelDelta:0},deltaZ:0,deltaMode:0}),HS=Ln(FS),GS=O({},Ca,{newState:0,oldState:0,source:0}),VS=Ln(GS),kS=[9,13,27,32],Wu=ta&&"CompositionEvent"in window,xo=null;ta&&"documentMode"in document&&(xo=document.documentMode);var XS=ta&&"TextEvent"in window&&!xo,pm=ta&&(!Wu||xo&&8<xo&&11>=xo),mm=" ",gm=!1;function _m(t,n){switch(t){case"keyup":return kS.indexOf(n.keyCode)!==-1;case"keydown":return n.keyCode!==229;case"keypress":case"mousedown":case"focusout":return!0;default:return!1}}function vm(t){return t=t.detail,typeof t=="object"&&"data"in t?t.data:null}var ns=!1;function qS(t,n){switch(t){case"compositionend":return vm(n);case"keypress":return n.which!==32?null:(gm=!0,mm);case"textInput":return t=n.data,t===mm&&gm?null:t;default:return null}}function YS(t,n){if(ns)return t==="compositionend"||!Wu&&_m(t,n)?(t=cm(),Al=Vu=Ra=null,ns=!1,t):null;switch(t){case"paste":return null;case"keypress":if(!(n.ctrlKey||n.altKey||n.metaKey)||n.ctrlKey&&n.altKey){if(n.char&&1<n.char.length)return n.char;if(n.which)return String.fromCharCode(n.which)}return null;case"compositionend":return pm&&n.locale!=="ko"?null:n.data;default:return null}}var WS={color:!0,date:!0,datetime:!0,"datetime-local":!0,email:!0,month:!0,number:!0,password:!0,range:!0,search:!0,tel:!0,text:!0,time:!0,url:!0,week:!0};function xm(t){var n=t&&t.nodeName&&t.nodeName.toLowerCase();return n==="input"?!!WS[t.type]:n==="textarea"}function Sm(t,n,a,r){ts?es?es.push(r):es=[r]:ts=r,n=Uc(n,"onChange"),0<n.length&&(a=new wl("onChange","change",null,a,r),t.push({event:a,listeners:n}))}var So=null,yo=null;function jS(t){o_(t,0)}function Ul(t){var n=ln(t);if(em(n))return t}function ym(t,n){if(t==="change")return n}var Mm=!1;if(ta){var ju;if(ta){var Zu="oninput"in document;if(!Zu){var Em=document.createElement("div");Em.setAttribute("oninput","return;"),Zu=typeof Em.oninput=="function"}ju=Zu}else ju=!1;Mm=ju&&(!document.documentMode||9<document.documentMode)}function Tm(){So&&(So.detachEvent("onpropertychange",bm),yo=So=null)}function bm(t){if(t.propertyName==="value"&&Ul(yo)){var n=[];Sm(n,yo,t,Fu(t)),lm(jS,n)}}function ZS(t,n,a){t==="focusin"?(Tm(),So=n,yo=a,So.attachEvent("onpropertychange",bm)):t==="focusout"&&Tm()}function KS(t){if(t==="selectionchange"||t==="keyup"||t==="keydown")return Ul(yo)}function QS(t,n){if(t==="click")return Ul(n)}function JS(t,n){if(t==="input"||t==="change")return Ul(n)}function $S(t,n){return t===n&&(t!==0||1/t===1/n)||t!==t&&n!==n}var Jn=typeof Object.is=="function"?Object.is:$S;function Mo(t,n){if(Jn(t,n))return!0;if(typeof t!="object"||t===null||typeof n!="object"||n===null)return!1;var a=Object.keys(t),r=Object.keys(n);if(a.length!==r.length)return!1;for(r=0;r<a.length;r++){var c=a[r];if(!ie.call(n,c)||!Jn(t[c],n[c]))return!1}return!0}function Ku(t){if(t=t||(typeof document<"u"?document:void 0),typeof t>"u")return null;try{return t.activeElement||t.body}catch{return t.body}}function Am(t){for(;t&&t.firstChild;)t=t.firstChild;return t}function Rm(t,n){var a=Am(t);t=0;for(var r;a;){if(a.nodeType===3){if(r=t+a.textContent.length,t<=n&&r>=n)return{node:a,offset:n-t};t=r}t:{for(;a;){if(a.nextSibling){a=a.nextSibling;break t}a=a.parentNode}a=void 0}a=Am(a)}}function Cm(t,n){return t&&n?t===n?!0:t&&t.nodeType===3?!1:n&&n.nodeType===3?Cm(t,n.parentNode):"contains"in t?t.contains(n):t.compareDocumentPosition?!!(t.compareDocumentPosition(n)&16):!1:!1}function wm(t){t=t!=null&&t.ownerDocument!=null&&t.ownerDocument.defaultView!=null?t.ownerDocument.defaultView:window;for(var n=Ku(t.document);n instanceof t.HTMLIFrameElement;){try{var a=typeof n.contentWindow.location.href=="string"}catch{a=!1}if(a)t=n.contentWindow;else break;n=Ku(t.document)}return n}function Qu(t){var n=t&&t.nodeName&&t.nodeName.toLowerCase();return n&&(n==="input"&&(t.type==="text"||t.type==="search"||t.type==="tel"||t.type==="url"||t.type==="password")||n==="textarea"||t.contentEditable==="true")}var ty=ta&&"documentMode"in document&&11>=document.documentMode,is=null,Ju=null,Eo=null,$u=!1;function Dm(t,n,a){var r=a.window===a?a.document:a.nodeType===9?a:a.ownerDocument;$u||is==null||is!==Ku(r)||(r=is,"selectionStart"in r&&Qu(r)?r={start:r.selectionStart,end:r.selectionEnd}:(r=(r.ownerDocument&&r.ownerDocument.defaultView||window).getSelection(),r={anchorNode:r.anchorNode,anchorOffset:r.anchorOffset,focusNode:r.focusNode,focusOffset:r.focusOffset}),Eo&&Mo(Eo,r)||(Eo=r,r=Uc(Ju,"onSelect"),0<r.length&&(n=new wl("onSelect","select",null,n,a),t.push({event:n,listeners:r}),n.target=is)))}function gr(t,n){var a={};return a[t.toLowerCase()]=n.toLowerCase(),a["Webkit"+t]="webkit"+n,a["Moz"+t]="moz"+n,a}var as={animationend:gr("Animation","AnimationEnd"),animationiteration:gr("Animation","AnimationIteration"),animationstart:gr("Animation","AnimationStart"),transitionrun:gr("Transition","TransitionRun"),transitionstart:gr("Transition","TransitionStart"),transitioncancel:gr("Transition","TransitionCancel"),transitionend:gr("Transition","TransitionEnd")},tf={},Um={};ta&&(Um=document.createElement("div").style,"AnimationEvent"in window||(delete as.animationend.animation,delete as.animationiteration.animation,delete as.animationstart.animation),"TransitionEvent"in window||delete as.transitionend.transition);function _r(t){if(tf[t])return tf[t];if(!as[t])return t;var n=as[t],a;for(a in n)if(n.hasOwnProperty(a)&&a in Um)return tf[t]=n[a];return t}var Nm=_r("animationend"),Lm=_r("animationiteration"),Om=_r("animationstart"),ey=_r("transitionrun"),ny=_r("transitionstart"),iy=_r("transitioncancel"),Pm=_r("transitionend"),zm=new Map,ef="abort auxClick beforeToggle cancel canPlay canPlayThrough click close contextMenu copy cut drag dragEnd dragEnter dragExit dragLeave dragOver dragStart drop durationChange emptied encrypted ended error fullscreenChange fullscreenError gotPointerCapture input invalid keyDown keyPress keyUp load loadedData loadedMetadata loadStart lostPointerCapture mouseDown mouseMove mouseOut mouseOver mouseUp paste pause play playing pointerCancel pointerDown pointerMove pointerOut pointerOver pointerUp progress rateChange reset resize seeked seeking stalled submit suspend timeUpdate touchCancel touchEnd touchStart volumeChange scroll toggle touchMove waiting wheel".split(" ");ef.push("scrollEnd");function Mi(t,n){zm.set(t,n),Rn(n,[t])}var ay=0;function ea(t,n){if(t.name!=null&&t.name!=="auto")return t.name;if(n.autoName!==null)return n.autoName;t=Ai.identifierPrefix;var a=ay++;return t="_"+t+"t_"+a.toString(32)+"_",n.autoName=t}function Im(t){if(t==null||typeof t=="string")return t;var n=null,a=Ts;if(a!==null)for(var r=0;r<a.length;r++){var c=t[a[r]];if(c!=null){if(c==="none")return"none";n=n==null?c:n+(" "+c)}}return n??t.default}function na(t,n){return t=Im(t),n=Im(n),n==null?t==="auto"?null:t:n==="auto"?null:n}var Nl=typeof reportError=="function"?reportError:function(t){if(typeof window=="object"&&typeof window.ErrorEvent=="function"){var n=new window.ErrorEvent("error",{bubbles:!0,cancelable:!0,message:typeof t=="object"&&t!==null&&typeof t.message=="string"?String(t.message):String(t),error:t});if(!window.dispatchEvent(n))return}else if(typeof process=="object"&&typeof process.emit=="function"){process.emit("uncaughtException",t);return}console.error(t)},ui=[],rs=0,nf=0;function Ll(){for(var t=rs,n=nf=rs=0;n<t;){var a=ui[n];ui[n++]=null;var r=ui[n];ui[n++]=null;var c=ui[n];ui[n++]=null;var u=ui[n];if(ui[n++]=null,r!==null&&c!==null){var m=r.pending;m===null?c.next=c:(c.next=m.next,m.next=c),r.pending=c}u!==0&&Bm(a,c,u)}}function Ol(t,n,a,r){ui[rs++]=t,ui[rs++]=n,ui[rs++]=a,ui[rs++]=r,nf|=r,t.lanes|=r,t=t.alternate,t!==null&&(t.lanes|=r)}function af(t,n,a,r){return Ol(t,n,a,r),Pl(t)}function vr(t,n){return Ol(t,null,null,n),Pl(t)}function Bm(t,n,a){t.lanes|=a;var r=t.alternate;r!==null&&(r.lanes|=a);for(var c=!1,u=t.return;u!==null;)u.childLanes|=a,r=u.alternate,r!==null&&(r.childLanes|=a),u.tag===22&&(t=u.stateNode,t===null||t._visibility&1||(c=!0)),t=u,u=u.return;return t.tag===3?(u=t.stateNode,c&&n!==null&&(c=31-bn(a),t=u.hiddenUpdates,r=t[c],r===null?t[c]=[n]:r.push(n),n.lane=a|536870912),u):null}function Pl(t){if(50<qo)throw qo=0,Tc=null,Error(s(185));for(var n=t.return;n!==null;)t=n,n=t.return;return t.tag===3?t.stateNode:null}var ss={};function ry(t,n,a,r){this.tag=t,this.key=a,this.sibling=this.child=this.return=this.stateNode=this.type=this.elementType=null,this.index=0,this.refCleanup=this.ref=null,this.pendingProps=n,this.dependencies=this.memoizedState=this.updateQueue=this.memoizedProps=null,this.mode=r,this.subtreeFlags=this.flags=0,this.deletions=null,this.childLanes=this.lanes=0,this.alternate=null}function Fn(t,n,a,r){return new ry(t,n,a,r)}function rf(t){return t=t.prototype,!(!t||!t.isReactComponent)}function ia(t,n){var a=t.alternate;return a===null?(a=Fn(t.tag,n,t.key,t.mode),a.elementType=t.elementType,a.type=t.type,a.stateNode=t.stateNode,a.alternate=t,t.alternate=a):(a.pendingProps=n,a.type=t.type,a.flags=0,a.subtreeFlags=0,a.deletions=null),a.flags=t.flags&1206910976,a.childLanes=t.childLanes,a.lanes=t.lanes,a.child=t.child,a.memoizedProps=t.memoizedProps,a.memoizedState=t.memoizedState,a.updateQueue=t.updateQueue,n=t.dependencies,a.dependencies=n===null?null:{lanes:n.lanes,firstContext:n.firstContext},a.sibling=t.sibling,a.index=t.index,a.ref=t.ref,a.refCleanup=t.refCleanup,a}function Fm(t,n){t.flags&=1206910978;var a=t.alternate;return a===null?(t.childLanes=0,t.lanes=n,t.child=null,t.subtreeFlags=0,t.memoizedProps=null,t.memoizedState=null,t.updateQueue=null,t.dependencies=null,t.stateNode=null):(t.childLanes=a.childLanes,t.lanes=a.lanes,t.child=a.child,t.subtreeFlags=0,t.deletions=null,t.memoizedProps=a.memoizedProps,t.memoizedState=a.memoizedState,t.updateQueue=a.updateQueue,t.type=a.type,n=a.dependencies,t.dependencies=n===null?null:{lanes:n.lanes,firstContext:n.firstContext}),t}function zl(t,n,a,r,c,u){var m=0;if(r=t,typeof r=="function")rf(r)&&(m=1);else if(typeof r=="string")m=LM(t,a,he.current)?26:t==="html"||t==="head"||t==="body"?27:5;else t:switch(r){case Gt:return t=Fn(31,a,n,c),t.elementType=Gt,t.lanes=u,t;case B:return xr(a.children,c,u,n);case ut:m=8,c|=24;break;case ct:return t=Fn(12,a,n,c|2),t.elementType=ct,t.lanes=u,t;case it:return t=Fn(13,a,n,c),t.elementType=it,t.lanes=u,t;case j:return t=Fn(19,a,n,c),t.elementType=j,t.lanes=u,t;case ne:case A:return t=c|32,t=Fn(30,a,n,t),t.elementType=A,t.lanes=u,t.stateNode={autoName:null,paired:null,clones:null,ref:null},t;default:if(typeof r=="object"&&r!==null)switch(r.$$typeof){case st:m=10;break t;case gt:m=9;break t;case q:m=11;break t;case St:m=14;break t;case yt:m=16,r=null;break t}m=29,a=Error(s(130,t===null?"null":typeof t,"")),r=null}return n=Fn(m,a,n,c),n.elementType=t,n.type=r,n.lanes=u,n}function xr(t,n,a,r){return t=Fn(7,t,r,n),t.lanes=a,t}function sf(t,n,a){return t=Fn(6,t,null,n),t.lanes=a,t}function Hm(t){var n=Fn(18,null,null,0);return n.stateNode=t,n}function of(t,n,a){return n=Fn(4,t.children!==null?t.children:[],t.key,n),n.lanes=a,n.stateNode={containerInfo:t.containerInfo,pendingChildren:null,implementation:t.implementation},n}var Gm=new WeakMap;function fi(t,n){if(typeof t=="object"&&t!==null){var a=Gm.get(t);return a!==void 0?a:(n={value:t,source:n,stack:te(n)},Gm.set(t,n),n)}return{value:t,source:n,stack:te(n)}}var os=[],ls=0,Il=null,To=0,hi=[],di=0,wa=null,Ii=1,Bi="";function aa(t,n){os[ls++]=To,os[ls++]=Il,Il=t,To=n}function Vm(t,n,a){hi[di++]=Ii,hi[di++]=Bi,hi[di++]=wa,wa=t;var r=Ii;t=Bi;var c=32-bn(r)-1;r&=~(1<<c),a+=1;var u=32-bn(n)+c;if(30<u){var m=c-c%5;u=(r&(1<<m)-1).toString(32),r>>=m,c-=m,Ii=1<<32-bn(n)+c|a<<c|r,Bi=u+t}else Ii=1<<u|a<<c|r,Bi=t}function Bl(t){t.return!==null&&(aa(t,1),Vm(t,1,0))}function lf(t){for(;t===Il;)Il=os[--ls],os[ls]=null,To=os[--ls],os[ls]=null;for(;t===wa;)wa=hi[--di],hi[di]=null,Bi=hi[--di],hi[di]=null,Ii=hi[--di],hi[di]=null}function km(t,n){hi[di++]=Ii,hi[di++]=Bi,hi[di++]=wa,Ii=n.id,Bi=n.overflow,wa=t}var pn=null,Ve=null,ge=!1,Da=null,pi=!1,cf=Error(s(519));function Ua(t){var n=Error(s(418,1<arguments.length&&arguments[1]!==void 0&&arguments[1]?"text":"HTML",""));throw bo(fi(n,t)),cf}function Xm(t){var n=t.stateNode,a=t.type,r=t.memoizedProps;switch(n[Kt]=t,n[Bt]=r,a){case"dialog":Se("cancel",n),Se("close",n);break;case"iframe":case"object":case"embed":Se("load",n);break;case"video":case"audio":for(a=0;a<Wo.length;a++)Se(Wo[a],n);break;case"source":Se("error",n);break;case"img":case"image":case"link":Se("error",n),Se("load",n);break;case"details":Se("toggle",n);break;case"input":Se("invalid",n),nm(n,r.value,r.defaultValue,r.checked,r.defaultChecked,r.type,r.name,!0);break;case"select":Se("invalid",n);break;case"textarea":Se("invalid",n),am(n,r.value,r.defaultValue,r.children)}a=r.children,typeof a!="string"&&typeof a!="number"&&typeof a!="bigint"||n.textContent===""+a||r.suppressHydrationWarning===!0||f_(n.textContent,a)?(r.popover!=null&&(Se("beforetoggle",n),Se("toggle",n)),r.onScroll!=null&&Se("scroll",n),r.onScrollEnd!=null&&Se("scrollend",n),r.onClick!=null&&(n.onclick=zi),n=!0):n=!1,n||Ua(t,!0)}function Fl(t){for(pn=t.return;pn;)switch(pn.tag){case 5:case 31:case 13:pi=!1;return;case 27:case 3:pi=!0;return;default:pn=pn.return}}function cs(t){if(t!==pn)return!1;if(!ge)return Fl(t),ge=!0,!1;var n=t.tag,a;if((a=n!==3&&n!==27)&&((a=n===5)&&(a=t.type,a=!(a!=="form"&&a!=="button")||Fh(t.type,t.memoizedProps)),a=!a),a&&Ve&&Ua(t),Fl(t),n===13){if(t=t.memoizedState,t=t!==null?t.dehydrated:null,!t)throw Error(s(317));Ve=D_(t)}else if(n===31){if(t=t.memoizedState,t=t!==null?t.dehydrated:null,!t)throw Error(s(317));Ve=D_(t)}else n===27?(n=Ve,Wa(t.type)?(t=jh,jh=null,Ve=t):Ve=n):Ve=pn?gi(t.stateNode.nextSibling):null;return!0}function Sr(){Ve=pn=null,ge=!1}function uf(){var t=Da;return t!==null&&(Vn===null?Vn=t:Vn.push.apply(Vn,t),Da=null),t}function bo(t){Da===null?Da=[t]:Da.push(t)}var ff=ae(null),yr=null,ra=null;function Na(t,n,a){Rt(ff,n._currentValue),n._currentValue=a}function sa(t){t._currentValue=ff.current,Jt(ff)}function Hl(t,n,a){for(;t!==null;){var r=t.alternate;if((t.childLanes&n)!==n?(t.childLanes|=n,r!==null&&(r.childLanes|=n)):r!==null&&(r.childLanes&n)!==n&&(r.childLanes|=n),t===a)break;t=t.return}}function hf(t,n,a,r){var c=t.child;for(c!==null&&(c.return=t);c!==null;){var u=c.dependencies;if(u!==null){var m=c.child;u=u.firstContext;t:for(;u!==null;){var E=u;u=c;for(var L=0;L<n.length;L++)if(E.context===n[L]){u.lanes|=a,E=u.alternate,E!==null&&(E.lanes|=a),Hl(u.return,a,t),r||(m=null);break t}u=E.next}}else if(c.tag===18){if(m=c.return,m===null)throw Error(s(341));m.lanes|=a,u=m.alternate,u!==null&&(u.lanes|=a),Hl(m,a,t),m=null}else c.tag===13&&c.memoizedState!==null&&c.memoizedState.dehydrated===null?(c.lanes|=a,m=c.alternate,m!==null&&(m.lanes|=a),Hl(c.return,a,t),m=c.child,m=m!==null?m.sibling:null):m=c.child;if(m!==null)m.return=c;else for(m=c;m!==null;){if(m===t){m=null;break}if(c=m.sibling,c!==null){c.return=m.return,m=c;break}m=m.return}c=m}}function Mr(t,n,a,r){t=null;for(var c=n,u=!1;c!==null;){if(!u){if((c.flags&524288)!==0)u=!0;else if((c.flags&262144)!==0)break}if(c.tag===10){var m=c.alternate;if(m===null)throw Error(s(387));if(m=m.memoizedProps,m!==null){var E=c.type;Jn(c.pendingProps.value,m.value)||(t!==null?t.push(E):t=[E])}}else if(c===T.current){if(m=c.alternate,m===null)throw Error(s(387));m.memoizedState.memoizedState!==c.memoizedState.memoizedState&&(t!==null?t.push(Os):t=[Os])}c=c.return}return t!==null&&hf(n,t,a,r),n.flags|=262144,t!==null}function Gl(t){for(t=t.firstContext;t!==null;){if(!Jn(t.context._currentValue,t.memoizedValue))return!0;t=t.next}return!1}function Er(t){yr=t,ra=null,t=t.dependencies,t!==null&&(t.firstContext=null)}function vn(t){return qm(yr,t)}function Vl(t,n){return yr===null&&Er(t),qm(t,n)}function qm(t,n){var a=n._currentValue;if(n={context:n,memoizedValue:a,next:null},ra===null){if(t===null)throw Error(s(308));ra=n,t.dependencies={lanes:0,firstContext:n},t.flags|=524288}else ra=ra.next=n;return a}var sy=typeof AbortController<"u"?AbortController:function(){var t=[],n=this.signal={aborted:!1,addEventListener:function(a,r){t.push(r)}};this.abort=function(){n.aborted=!0,t.forEach(function(a){return a()})}},oy=o.unstable_scheduleCallback,ly=o.unstable_NormalPriority,en={$$typeof:st,Consumer:null,Provider:null,_currentValue:null,_currentValue2:null,_threadCount:0};function df(){return{controller:new sy,data:new Map,refCount:0}}function Ao(t){t.refCount--,t.refCount===0&&oy(ly,function(){t.controller.abort()})}function Ym(t,n){if((t.pendingLanes&4194048)!==0){var a=t.transitionTypes;for(a===null&&(a=t.transitionTypes=[]),t=0;t<n.length;t++){var r=n[t];a.indexOf(r)===-1&&a.push(r)}}}var Ro=null;function cy(t){var n=t.transitionTypes;return t.transitionTypes=null,n}var Co=null,pf=0,Tr=0,us=null;function uy(t,n){if(Co===null){var a=Co=[];pf=0,Tr=Dh(),us={status:"pending",value:void 0,then:function(r){a.push(r)}}}return pf++,n.then(Wm,Wm),n}function Wm(){if(--pf===0&&(Ro=null,Co!==null)){us!==null&&(us.status="fulfilled");var t=Co;Co=null,Tr=0,us=null;for(var n=0;n<t.length;n++)(0,t[n])()}}function fy(t,n){var a=[],r={status:"pending",value:null,reason:null,then:function(c){a.push(c)}};return t.then(function(){r.status="fulfilled",r.value=n;for(var c=0;c<a.length;c++)(0,a[c])(n)},function(c){for(r.status="rejected",r.reason=c,c=0;c<a.length;c++)(0,a[c])(void 0)}),r}var jm=Et.S;Et.S=function(t,n){if(H0=V(),typeof n=="object"&&n!==null&&typeof n.then=="function"&&uy(t,n),Ro!==null)for(var a=Cs;a!==null;)Ym(a,Ro),a=a.next;if(a=t.types,a!==null){for(var r=Cs;r!==null;)Ym(r,a),r=r.next;if(Tr!==0){r=Ro,r===null&&(r=Ro=[]);for(var c=0;c<a.length;c++){var u=a[c];r.indexOf(u)===-1&&r.push(u)}}}jm!==null&&jm(t,n)};var br=ae(null);function mf(){var t=br.current;return t!==null?t:Ge.pooledCache}function kl(t,n){n===null?Rt(br,br.current):Rt(br,n.pool)}function Zm(){var t=mf();return t===null?null:{parent:en._currentValue,pool:t}}var fs=Error(s(460)),gf=Error(s(474)),Xl=Error(s(542)),ql={then:function(){}};function Km(t){return t=t.status,t==="fulfilled"||t==="rejected"}function Qm(t,n,a){switch(a=t[a],a===void 0?t.push(n):a!==n&&(n.then(zi,zi),n=a),n.status){case"fulfilled":return n.value;case"rejected":throw t=n.reason,$m(t),t===void 0&&!("reason"in n)?Error(s(600)):t;default:if(typeof n.status=="string")n.then(zi,zi);else{if(t=Ge,t!==null&&100<t.shellSuspendCounter)throw Error(s(482));t=n,t.status="pending",t.then(function(r){if(n.status==="pending"){var c=n;c.status="fulfilled",c.value=r}},function(r){if(n.status==="pending"){var c=n;c.status="rejected",c.reason=r}})}switch(n.status){case"fulfilled":return n.value;case"rejected":throw t=n.reason,$m(t),t}throw Rr=n,fs}}function Ar(t){try{var n=t._init;return n(t._payload)}catch(a){throw a!==null&&typeof a=="object"&&typeof a.then=="function"?(Rr=a,fs):a}}var Rr=null;function Jm(){if(Rr===null)throw Error(s(459));var t=Rr;return Rr=null,t}function $m(t){if(t===fs||t===Xl)throw Error(s(483))}var hs=null,wo=0;function Yl(t){var n=wo;return wo+=1,hs===null&&(hs=[]),Qm(hs,t,n)}function La(t,n){n=n.props.ref,t.ref=n!==void 0?n:null}function Wl(t,n){throw n.$$typeof===F?Error(s(525)):(t=Object.prototype.toString.call(n),Error(s(31,t==="[object Object]"?"object with keys {"+Object.keys(n).join(", ")+"}":t)))}function tg(t){function n(Y,I){if(t){var Q=Y.deletions;Q===null?(Y.deletions=[I],Y.flags|=16):Q.push(I)}}function a(Y,I){if(!t)return null;for(;I!==null;)n(Y,I),I=I.sibling;return null}function r(Y){for(var I=new Map;Y!==null;)Y.key===null?I.set(Y.index,Y):I.set(Y.key,Y),Y=Y.sibling;return I}function c(Y,I){return Y=ia(Y,I),Y.index=0,Y.sibling=null,Y}function u(Y,I,Q){return Y.index=Q,t?(Q=Y.alternate,Q!==null?(Q=Q.index,Q<I?(Y.flags|=2,I):Q):(Y.flags|=134217730,I)):(Y.flags|=1048576,I)}function m(Y){return t&&Y.alternate===null&&(Y.flags|=134217730),Y}function E(Y,I,Q,ht){return I===null||I.tag!==6?(I=sf(Q,Y.mode,ht),I.return=Y,I):(I=c(I,Q),I.return=Y,I)}function L(Y,I,Q,ht){var Ht=Q.type;return Ht===B?(Y=et(Y,I,Q.props.children,ht,Q.key),La(Y,Q),Y):I!==null&&(I.elementType===Ht||typeof Ht=="object"&&Ht!==null&&Ht.$$typeof===yt&&Ar(Ht)===I.type)?(I=c(I,Q.props),La(I,Q),I.return=Y,I):(I=zl(Q.type,Q.key,Q.props,null,Y.mode,ht),La(I,Q),I.return=Y,I)}function W(Y,I,Q,ht){return I===null||I.tag!==4||I.stateNode.containerInfo!==Q.containerInfo||I.stateNode.implementation!==Q.implementation?(I=of(Q,Y.mode,ht),I.return=Y,I):(I=c(I,Q.children||[]),I.return=Y,I)}function et(Y,I,Q,ht,Ht){return I===null||I.tag!==7?(I=xr(Q,Y.mode,ht,Ht),I.return=Y,I):(I=c(I,Q),I.return=Y,I)}function dt(Y,I,Q){if(typeof I=="string"&&I!==""||typeof I=="number"||typeof I=="bigint")return I=sf(""+I,Y.mode,Q),I.return=Y,I;if(typeof I=="object"&&I!==null){switch(I.$$typeof){case D:return Q=zl(I.type,I.key,I.props,null,Y.mode,Q),La(Q,I),Q.return=Y,Q;case w:return I=of(I,Y.mode,Q),I.return=Y,I;case yt:return I=Ar(I),dt(Y,I,Q)}if(Ut(I)||at(I))return I=xr(I,Y.mode,Q,null),I.return=Y,I;if(typeof I.then=="function")return dt(Y,Yl(I),Q);if(I.$$typeof===st)return dt(Y,Vl(Y,I),Q);Wl(Y,I)}return null}function k(Y,I,Q,ht){var Ht=I!==null?I.key:null;if(typeof Q=="string"&&Q!==""||typeof Q=="number"||typeof Q=="bigint")return Ht!==null?null:E(Y,I,""+Q,ht);if(typeof Q=="object"&&Q!==null){switch(Q.$$typeof){case D:return Q.key===Ht?L(Y,I,Q,ht):null;case w:return Q.key===Ht?W(Y,I,Q,ht):null;case yt:return Q=Ar(Q),k(Y,I,Q,ht)}if(Ut(Q)||at(Q))return Ht!==null?null:et(Y,I,Q,ht,null);if(typeof Q.then=="function")return k(Y,I,Yl(Q),ht);if(Q.$$typeof===st)return k(Y,I,Vl(Y,Q),ht);Wl(Y,Q)}return null}function $(Y,I,Q,ht,Ht){if(typeof ht=="string"&&ht!==""||typeof ht=="number"||typeof ht=="bigint")return Y=Y.get(Q)||null,E(I,Y,""+ht,Ht);if(typeof ht=="object"&&ht!==null){switch(ht.$$typeof){case D:return Y=Y.get(ht.key===null?Q:ht.key)||null,L(I,Y,ht,Ht);case w:return Y=Y.get(ht.key===null?Q:ht.key)||null,W(I,Y,ht,Ht);case yt:return ht=Ar(ht),$(Y,I,Q,ht,Ht)}if(Ut(ht)||at(ht))return Y=Y.get(Q)||null,et(I,Y,ht,Ht,null);if(typeof ht.then=="function")return $(Y,I,Q,Yl(ht),Ht);if(ht.$$typeof===st)return $(Y,I,Q,Vl(I,ht),Ht);Wl(I,ht)}return null}function wt(Y,I,Q,ht){for(var Ht=null,Me=null,Qt=I,ee=I=0,rn=null;Qt!==null&&ee<Q.length;ee++){Qt.index>ee?(rn=Qt,Qt=null):rn=Qt.sibling;var Ae=k(Y,Qt,Q[ee],ht);if(Ae===null){Qt===null&&(Qt=rn);break}t&&Qt&&Ae.alternate===null&&n(Y,Qt),I=u(Ae,I,ee),Me===null?Ht=Ae:Me.sibling=Ae,Me=Ae,Qt=rn}if(ee===Q.length)return a(Y,Qt),ge&&aa(Y,ee),Ht;if(Qt===null){for(;ee<Q.length;ee++)Qt=dt(Y,Q[ee],ht),Qt!==null&&(I=u(Qt,I,ee),Me===null?Ht=Qt:Me.sibling=Qt,Me=Qt);return ge&&aa(Y,ee),Ht}for(Qt=r(Qt);ee<Q.length;ee++)rn=$(Qt,Y,ee,Q[ee],ht),rn!==null&&(t&&(Ae=rn.alternate,Ae!==null&&Qt.delete(Ae.key===null?ee:Ae.key)),I=u(rn,I,ee),Me===null?Ht=rn:Me.sibling=rn,Me=rn);return t&&Qt.forEach(function(Ja){return n(Y,Ja)}),ge&&aa(Y,ee),Ht}function qt(Y,I,Q,ht){if(Q==null)throw Error(s(151));for(var Ht=null,Me=null,Qt=I,ee=I=0,rn=null,Ae=Q.next();Qt!==null&&!Ae.done;ee++,Ae=Q.next()){Qt.index>ee?(rn=Qt,Qt=null):rn=Qt.sibling;var Ja=k(Y,Qt,Ae.value,ht);if(Ja===null){Qt===null&&(Qt=rn);break}t&&Qt&&Ja.alternate===null&&n(Y,Qt),I=u(Ja,I,ee),Me===null?Ht=Ja:Me.sibling=Ja,Me=Ja,Qt=rn}if(Ae.done)return a(Y,Qt),ge&&aa(Y,ee),Ht;if(Qt===null){for(;!Ae.done;ee++,Ae=Q.next())Ae=dt(Y,Ae.value,ht),Ae!==null&&(I=u(Ae,I,ee),Me===null?Ht=Ae:Me.sibling=Ae,Me=Ae);return ge&&aa(Y,ee),Ht}for(Qt=r(Qt);!Ae.done;ee++,Ae=Q.next())Ae=$(Qt,Y,ee,Ae.value,ht),Ae!==null&&(t&&(rn=Ae.alternate,rn!==null&&Qt.delete(rn.key===null?ee:rn.key)),I=u(Ae,I,ee),Me===null?Ht=Ae:Me.sibling=Ae,Me=Ae);return t&&Qt.forEach(function(qM){return n(Y,qM)}),ge&&aa(Y,ee),Ht}function ue(Y,I,Q,ht){if(typeof Q=="object"&&Q!==null&&Q.type===B&&Q.key===null&&Q.props.ref===void 0&&(Q=Q.props.children),typeof Q=="object"&&Q!==null){switch(Q.$$typeof){case D:t:{for(var Ht=Q.key;I!==null;){if(I.key===Ht){if(Ht=Q.type,Ht===B){if(I.tag===7){a(Y,I.sibling),ht=c(I,Q.props.children),La(ht,Q),ht.return=Y,Y=ht;break t}}else if(I.elementType===Ht||typeof Ht=="object"&&Ht!==null&&Ht.$$typeof===yt&&Ar(Ht)===I.type){a(Y,I.sibling),ht=c(I,Q.props),La(ht,Q),ht.return=Y,Y=ht;break t}a(Y,I);break}else n(Y,I);I=I.sibling}Q.type===B?(ht=xr(Q.props.children,Y.mode,ht,Q.key),La(ht,Q),ht.return=Y,Y=ht):(ht=zl(Q.type,Q.key,Q.props,null,Y.mode,ht),La(ht,Q),ht.return=Y,Y=ht)}return m(Y);case w:t:{for(Ht=Q.key;I!==null;){if(I.key===Ht)if(I.tag===4&&I.stateNode.containerInfo===Q.containerInfo&&I.stateNode.implementation===Q.implementation){a(Y,I.sibling),ht=c(I,Q.children||[]),ht.return=Y,Y=ht;break t}else{a(Y,I);break}else n(Y,I);I=I.sibling}ht=of(Q,Y.mode,ht),ht.return=Y,Y=ht}return m(Y);case yt:return Q=Ar(Q),ue(Y,I,Q,ht)}if(Ut(Q))return wt(Y,I,Q,ht);if(at(Q)){if(Ht=at(Q),typeof Ht!="function")throw Error(s(150));return Q=Ht.call(Q),qt(Y,I,Q,ht)}if(typeof Q.then=="function")return ue(Y,I,Yl(Q),ht);if(Q.$$typeof===st)return ue(Y,I,Vl(Y,Q),ht);Wl(Y,Q)}return typeof Q=="string"&&Q!==""||typeof Q=="number"||typeof Q=="bigint"?(Q=""+Q,I!==null&&I.tag===6?(a(Y,I.sibling),ht=c(I,Q),ht.return=Y,Y=ht):(a(Y,I),ht=sf(Q,Y.mode,ht),ht.return=Y,Y=ht),m(Y)):a(Y,I)}return function(Y,I,Q,ht){try{wo=0;var Ht=ue(Y,I,Q,ht);return hs=null,Ht}catch(Qt){if(Qt===fs||Qt===Xl)throw Qt;var Me=Fn(29,Qt,null,Y.mode);return Me.lanes=ht,Me.return=Y,Me}finally{}}}var Cr=tg(!0),eg=tg(!1),Oa=!1;function _f(t){t.updateQueue={baseState:t.memoizedState,firstBaseUpdate:null,lastBaseUpdate:null,shared:{pending:null,lanes:0,hiddenCallbacks:null},callbacks:null}}function vf(t,n){t=t.updateQueue,n.updateQueue===t&&(n.updateQueue={baseState:t.baseState,firstBaseUpdate:t.firstBaseUpdate,lastBaseUpdate:t.lastBaseUpdate,shared:t.shared,callbacks:null})}function Pa(t){return{lane:t,tag:0,payload:null,callback:null,next:null}}function za(t,n,a){var r=t.updateQueue;if(r===null)return null;if(r=r.shared,(De&2)!==0){var c=r.pending;return c===null?n.next=n:(n.next=c.next,c.next=n),r.pending=n,n=Pl(t),Bm(t,null,a),n}return Ol(t,r,n,a),Pl(t)}function Do(t,n,a){if(n=n.updateQueue,n!==null&&(n=n.shared,(a&4194048)!==0)){var r=n.lanes;r&=t.pendingLanes,a|=r,n.lanes=a,lt(t,a)}}function xf(t,n){var a=t.updateQueue,r=t.alternate;if(r!==null&&(r=r.updateQueue,a===r)){var c=null,u=null;if(a=a.firstBaseUpdate,a!==null){do{var m={lane:a.lane,tag:a.tag,payload:a.payload,callback:null,next:null};u===null?c=u=m:u=u.next=m,a=a.next}while(a!==null);u===null?c=u=n:u=u.next=n}else c=u=n;a={baseState:r.baseState,firstBaseUpdate:c,lastBaseUpdate:u,shared:r.shared,callbacks:r.callbacks},t.updateQueue=a;return}t=a.lastBaseUpdate,t===null?a.firstBaseUpdate=n:t.next=n,a.lastBaseUpdate=n}var Sf=!1;function Uo(){if(Sf){var t=us;if(t!==null)throw t}}function No(t,n,a,r){Sf=!1;var c=t.updateQueue;Oa=!1;var u=c.firstBaseUpdate,m=c.lastBaseUpdate,E=c.shared.pending;if(E!==null){c.shared.pending=null;var L=E,W=L.next;L.next=null,m===null?u=W:m.next=W,m=L;var et=t.alternate;et!==null&&(et=et.updateQueue,E=et.lastBaseUpdate,E!==m&&(E===null?et.firstBaseUpdate=W:E.next=W,et.lastBaseUpdate=L))}if(u!==null){var dt=c.baseState;m=0,et=W=L=null,E=u;do{var k=E.lane&-536870913,$=k!==E.lane;if($?(ye&k)===k:(r&k)===k){k!==0&&k===Tr&&(Sf=!0),et!==null&&(et=et.next={lane:0,tag:E.tag,payload:E.payload,callback:null,next:null});t:{var wt=t,qt=E;k=n;var ue=a;switch(qt.tag){case 1:if(wt=qt.payload,typeof wt=="function"){dt=wt.call(ue,dt,k);break t}dt=wt;break t;case 3:wt.flags=wt.flags&-65537|128;case 0:if(wt=qt.payload,k=typeof wt=="function"?wt.call(ue,dt,k):wt,k==null)break t;dt=O({},dt,k);break t;case 2:Oa=!0}}k=E.callback,k!==null&&(t.flags|=64,$&&(t.flags|=8192),$=c.callbacks,$===null?c.callbacks=[k]:$.push(k))}else $={lane:k,tag:E.tag,payload:E.payload,callback:E.callback,next:null},et===null?(W=et=$,L=dt):et=et.next=$,m|=k;if(E=E.next,E===null){if(E=c.shared.pending,E===null)break;$=E,E=$.next,$.next=null,c.lastBaseUpdate=$,c.shared.pending=null}}while(!0);et===null&&(L=dt),c.baseState=L,c.firstBaseUpdate=W,c.lastBaseUpdate=et,u===null&&(c.shared.lanes=0),ka|=m,t.lanes=m,t.memoizedState=dt}}function ng(t,n){if(typeof t!="function")throw Error(s(191,t));t.call(n)}function ig(t,n){var a=t.callbacks;if(a!==null)for(t.callbacks=null,t=0;t<a.length;t++)ng(a[t],n)}var Ia=ae(null),jl=ae(0);function ag(t,n){t=fa,Rt(jl,t),Rt(Ia,n),fa=t|n.baseLanes}function yf(){Rt(jl,fa),Rt(Ia,Ia.current)}function Mf(){fa=jl.current,Jt(Ia),Jt(jl)}var xn=ae(null),Cn=null;function Ba(t){var n=t.alternate;Rt(Sn,Sn.current&1),Rt(xn,t),Cn===null&&(n===null||Ia.current!==null||n.memoizedState!==null)&&(Cn=t)}function Ef(t){Rt(Sn,Sn.current),Rt(xn,t),Cn===null&&(Cn=t)}function rg(t){t.tag===22?(Rt(Sn,Sn.current),Rt(xn,t),Cn===null&&(Cn=t)):Fa()}function Fa(){Rt(Sn,Sn.current),Rt(xn,xn.current)}function $n(t){Jt(xn),Cn===t&&(Cn=null),Jt(Sn)}var Sn=ae(0);function Lo(t,n){Rt(xn,xn.current),Rt(Sn,n)}function Tf(t){Jt(Sn),Jt(xn),Cn===t&&(Cn=null)}function Zl(t){for(var n=t;n!==null;){if(n.tag===13){var a=n.memoizedState;if(a!==null&&(a=a.dehydrated,a===null||Yh(a)||Wh(a)))return n}else if(n.tag===19&&n.memoizedProps.revealOrder!=="independent"){if((n.flags&128)!==0)return n}else if(n.child!==null){n.child.return=n,n=n.child;continue}if(n===t)break;for(;n.sibling===null;){if(n.return===null||n.return===t)return null;n=n.return}n.sibling.return=n.return,n=n.sibling}return null}var oa=0,ce=null,Be=null,nn=null,Kl=!1,ds=!1,wr=!1,Ql=0,Oo=0,ps=null,hy=0;function Ke(){throw Error(s(321))}function bf(t,n){if(n===null)return!1;for(var a=0;a<n.length&&a<t.length;a++)if(!Jn(t[a],n[a]))return!1;return!0}function Af(t,n,a,r,c,u){return oa=u,ce=n,n.memoizedState=null,n.updateQueue=null,n.lanes=0,Et.H=t===null||t.memoizedState===null?Vg:kg,wr=!1,u=a(r,c),wr=!1,ds&&(u=og(n,a,r,c)),sg(t),u}function sg(t){Et.H=ac;var n=Be!==null&&Be.next!==null;if(oa=0,nn=Be=ce=null,Kl=!1,Oo=0,ps=null,n)throw Error(s(300));t===null||an||(t=t.dependencies,t!==null&&Gl(t)&&(an=!0))}function og(t,n,a,r){ce=t;var c=0;do{if(ds&&(ps=null),Oo=0,ds=!1,25<=c)throw Error(s(301));if(c+=1,nn=Be=null,t.updateQueue!=null){var u=t.updateQueue;u.lastEffect=null,u.events=null,u.stores=null,u.memoCache!=null&&(u.memoCache.index=0)}Et.H=Sy,u=n(a,r)}while(ds);return u}function dy(){var t=Et.H,n=t.useState()[0];return n=typeof n.then=="function"?Po(n):n,t=t.useState()[0],(Be!==null?Be.memoizedState:null)!==t&&(ce.flags|=1024),n}function Rf(){var t=Ql!==0;return Ql=0,t}function Cf(t,n,a){n.updateQueue=t.updateQueue,n.flags&=-2053,t.lanes&=~a}function wf(t){if(Kl){for(t=t.memoizedState;t!==null;){var n=t.queue;n!==null&&(n.pending=null),t=t.next}Kl=!1}oa=0,nn=Be=ce=null,ds=!1,Oo=Ql=0,ps=null}function On(){var t={memoizedState:null,baseState:null,baseQueue:null,queue:null,next:null};return nn===null?ce.memoizedState=nn=t:nn=nn.next=t,nn}function tn(){if(Be===null){var t=ce.alternate;t=t!==null?t.memoizedState:null}else t=Be.next;var n=nn===null?ce.memoizedState:nn.next;if(n!==null)nn=n,Be=t;else{if(t===null)throw ce.alternate===null?Error(s(467)):Error(s(310));Be=t,t={memoizedState:Be.memoizedState,baseState:Be.baseState,baseQueue:Be.baseQueue,queue:Be.queue,next:null},nn===null?ce.memoizedState=nn=t:nn=nn.next=t}return nn}function Jl(){return{lastEffect:null,events:null,stores:null,memoCache:null}}function Po(t){var n=Oo;return Oo+=1,ps===null&&(ps=[]),t=Qm(ps,t,n),n=ce,(nn===null?n.memoizedState:nn.next)===null&&(n=n.alternate,Et.H=n===null||n.memoizedState===null?Vg:kg),t}function $l(t){if(t!==null&&typeof t=="object"){if(typeof t.then=="function")return Po(t);if(t.$$typeof===H)return;if(t.$$typeof===st)return vn(t)}throw Error(s(438,String(t)))}function Df(t){var n=null,a=ce.updateQueue;if(a!==null&&(n=a.memoCache),n==null){var r=ce.alternate;r!==null&&(r=r.updateQueue,r!==null&&(r=r.memoCache,r!=null&&(n={data:r.data.map(function(c){return c.slice()}),index:0})))}if(n==null&&(n={data:[],index:0}),a===null&&(a=Jl(),ce.updateQueue=a),a.memoCache=n,a=n.data[n.index],a===void 0)for(a=n.data[n.index]=Array(t),r=0;r<t;r++)a[r]=Dt;return n.index++,a}function la(t,n){return typeof n=="function"?n(t):n}function tc(t){var n=tn();return Uf(n,Be,t)}function Uf(t,n,a){var r=t.queue;if(r===null)throw Error(s(311));r.lastRenderedReducer=a;var c=t.baseQueue,u=r.pending;if(u!==null){if(c!==null){var m=c.next;c.next=u.next,u.next=m}n.baseQueue=c=u,r.pending=null}if(u=t.baseState,c===null)t.memoizedState=u;else{n=c.next;var E=m=null,L=null,W=n,et=!1;do{var dt=W.lane&-536870913;if(dt!==W.lane?(ye&dt)===dt:(oa&dt)===dt){var k=W.revertLane;if(k===0)L!==null&&(L=L.next={lane:0,revertLane:0,gesture:null,action:W.action,hasEagerState:W.hasEagerState,eagerState:W.eagerState,next:null}),dt===Tr&&(et=!0);else if((oa&k)===k){W=W.next,k===Tr&&(et=!0);continue}else dt={lane:0,revertLane:W.revertLane,gesture:null,action:W.action,hasEagerState:W.hasEagerState,eagerState:W.eagerState,next:null},L===null?(E=L=dt,m=u):L=L.next=dt,ce.lanes|=k,ka|=k;dt=W.action,wr&&a(u,dt),u=W.hasEagerState?W.eagerState:a(u,dt)}else k={lane:dt,revertLane:W.revertLane,gesture:W.gesture,action:W.action,hasEagerState:W.hasEagerState,eagerState:W.eagerState,next:null},L===null?(E=L=k,m=u):L=L.next=k,ce.lanes|=dt,ka|=dt;W=W.next}while(W!==null&&W!==n);if(L===null?m=u:L.next=E,!Jn(u,t.memoizedState)&&(an=!0,et&&(a=us,a!==null)))throw a;t.memoizedState=u,t.baseState=m,t.baseQueue=L,r.lastRenderedState=u}return c===null&&(r.lanes=0),[t.memoizedState,r.dispatch]}function Nf(t){var n=tn(),a=n.queue;if(a===null)throw Error(s(311));a.lastRenderedReducer=t;var r=a.dispatch,c=a.pending,u=n.memoizedState;if(c!==null){a.pending=null;var m=c=c.next;do u=t(u,m.action),m=m.next;while(m!==c);Jn(u,n.memoizedState)||(an=!0),n.memoizedState=u,n.baseQueue===null&&(n.baseState=u),a.lastRenderedState=u}return[u,r]}function lg(t,n,a){var r=ce,c=tn(),u=ge;if(u){if(a===void 0)throw Error(s(407));a=a()}else a=n();var m=!Jn((Be||c).memoizedState,a);if(m&&(c.memoizedState=a,an=!0),c=c.queue,Pf(fg.bind(null,r,c,t),[t]),t=c.getSnapshot!==n||m||nn!==null&&(nn.memoizedState.tag&1)!==0,ms(t?9:8,{destroy:void 0},ug.bind(null,r,c,a,n),null),t){if(r.flags|=2048,Ge===null)throw Error(s(349));u||(oa&127)!==0||cg(r,n,a)}return a}function cg(t,n,a){t.flags|=16384,t={getSnapshot:n,value:a},n=ce.updateQueue,n===null?(n=Jl(),ce.updateQueue=n,n.stores=[t]):(a=n.stores,a===null?n.stores=[t]:a.push(t))}function ug(t,n,a,r){n.value=a,n.getSnapshot=r,hg(n)&&dg(t)}function fg(t,n,a){return a(function(){hg(n)&&dg(t)})}function hg(t){var n=t.getSnapshot;t=t.value;try{var a=n();return!Jn(t,a)}catch{return!0}}function dg(t){var n=vr(t,2);n!==null&&kn(n,t,2)}function Lf(t){var n=On();if(typeof t=="function"){var a=t;if(t=a(),wr){dn(!0);try{a()}finally{dn(!1)}}}return n.memoizedState=n.baseState=t,n.queue={pending:null,lanes:0,dispatch:null,lastRenderedReducer:la,lastRenderedState:t},n}function pg(t,n,a,r){return t.baseState=a,Uf(t,Be,typeof r=="function"?r:la)}function py(t,n,a,r,c){if(ic(t))throw Error(s(485));if(t=n.action,t!==null){var u={payload:c,action:t,next:null,isTransition:!0,status:"pending",value:null,reason:null,listeners:[],then:function(m){u.listeners.push(m)}};Et.T!==null?a(!0):u.isTransition=!1,r(u),a=n.pending,a===null?(u.next=n.pending=u,mg(n,u)):(u.next=a.next,n.pending=a.next=u)}}function mg(t,n){var a=n.action,r=n.payload,c=t.state;if(n.isTransition){var u=Et.T,m={};m.types=u!==null?u.types:null,Et.T=m;try{var E=a(c,r),L=Et.S;L!==null&&L(m,E),gg(t,n,E)}catch(W){Of(t,n,W)}finally{u!==null&&m.types!==null&&(u.types=m.types),Et.T=u}}else try{u=a(c,r),gg(t,n,u)}catch(W){Of(t,n,W)}}function gg(t,n,a){a!==null&&typeof a=="object"&&typeof a.then=="function"?a.then(function(r){_g(t,n,r)},function(r){return Of(t,n,r)}):_g(t,n,a)}function _g(t,n,a){n.status="fulfilled",n.value=a,vg(n),t.state=a,n=t.pending,n!==null&&(a=n.next,a===n?t.pending=null:(a=a.next,n.next=a,mg(t,a)))}function Of(t,n,a){var r=t.pending;if(t.pending=null,r!==null){r=r.next;do n.status="rejected",n.reason=a,vg(n),n=n.next;while(n!==r)}t.action=null}function vg(t){t=t.listeners;for(var n=0;n<t.length;n++)(0,t[n])()}function xg(t,n){return n}function Sg(t,n){if(ge){var a=Ge.formState;if(a!==null){t:{var r=ce;if(ge){if(Ve){e:{for(var c=Ve,u=pi;c.nodeType!==8;){if(!u){c=null;break e}if(c=gi(c.nextSibling),c===null){c=null;break e}}u=c.data,c=u==="F!"||u==="F"?c:null}if(c){Ve=gi(c.nextSibling),r=c.data==="F!";break t}}Ua(r)}r=!1}r&&(n=a[0])}}return a=On(),a.memoizedState=a.baseState=n,r={pending:null,lanes:0,dispatch:null,lastRenderedReducer:xg,lastRenderedState:n},a.queue=r,a=Fg.bind(null,ce,r),r.dispatch=a,r=Lf(!1),u=Hf.bind(null,ce,!1,r.queue),r=On(),c={state:n,dispatch:null,action:t,pending:null},r.queue=c,a=py.bind(null,ce,c,u,a),c.dispatch=a,r.memoizedState=t,[n,a,!1]}function yg(t){var n=tn();return Mg(n,Be,t)}function Mg(t,n,a){if(n=Uf(t,n,xg)[0],t=tc(la)[0],typeof n=="object"&&n!==null&&typeof n.then=="function")try{var r=Po(n)}catch(m){throw m===fs?Xl:m}else r=n;n=tn();var c=n.queue,u=c.dispatch;return a!==n.memoizedState&&(ce.flags|=2048,ms(9,{destroy:void 0},my.bind(null,c,a),null)),[r,u,t]}function my(t,n){t.action=n}function Eg(t){var n=tn(),a=Be;if(a!==null)return Mg(n,a,t);tn(),n=n.memoizedState,a=tn();var r=a.queue.dispatch;return a.memoizedState=t,[n,r,!1]}function ms(t,n,a,r){return t={tag:t,create:a,deps:r,inst:n,next:null},n=ce.updateQueue,n===null&&(n=Jl(),ce.updateQueue=n),a=n.lastEffect,a===null?n.lastEffect=t.next=t:(r=a.next,a.next=t,t.next=r,n.lastEffect=t),t}function Tg(){return tn().memoizedState}function ec(t,n,a,r){var c=On();ce.flags|=t,c.memoizedState=ms(1|n,{destroy:void 0},a,r===void 0?null:r)}function nc(t,n,a,r){var c=tn();r=r===void 0?null:r;var u=c.memoizedState.inst;Be!==null&&r!==null&&bf(r,Be.memoizedState.deps)?c.memoizedState=ms(n,u,a,r):(ce.flags|=t,c.memoizedState=ms(1|n,u,a,r))}function bg(t,n){ec(8390656,8,t,n)}function Pf(t,n){nc(2048,8,t,n)}function gy(t){ce.flags|=4;var n=ce.updateQueue;if(n===null)n=Jl(),ce.updateQueue=n,n.events=[t];else{var a=n.events;a===null?n.events=[t]:a.push(t)}}function Ag(t){var n=tn().memoizedState;return gy({ref:n,nextImpl:t}),function(){if((De&2)!==0)throw Error(s(440));return n.impl.apply(void 0,arguments)}}function Rg(t,n){return nc(4,2,t,n)}function Cg(t,n){return nc(4,4,t,n)}function wg(t,n){if(typeof n=="function"){t=t();var a=n(t);return function(){typeof a=="function"?a():n(null)}}if(n!=null)return t=t(),n.current=t,function(){n.current=null}}function Dg(t,n,a){a=a!=null?a.concat([t]):null,nc(4,4,wg.bind(null,n,t),a)}function zf(){}function Ug(t,n){var a=tn();n=n===void 0?null:n;var r=a.memoizedState;return n!==null&&bf(n,r[1])?r[0]:(a.memoizedState=[t,n],t)}function Ng(t,n){var a=tn();n=n===void 0?null:n;var r=a.memoizedState;if(n!==null&&bf(n,r[1]))return r[0];if(r=t(),wr){dn(!0);try{t()}finally{dn(!1)}}return a.memoizedState=[r,n],r}function If(t,n,a){return a===void 0||(oa&1073741824)!==0&&(ye&261930)===0?t.memoizedState=n:(t.memoizedState=a,t=V0(),ce.lanes|=t,ka|=t,a)}function Lg(t,n,a,r){return Jn(a,n)?a:Ia.current!==null?(t=If(t,a,r),Jn(t,n)||(an=!0),t):(oa&106)===0||(oa&1073741824)!==0&&(ye&261930)===0?(an=!0,t.memoizedState=a):(t=V0(),ce.lanes|=t,ka|=t,n)}function Og(t,n,a,r,c){var u=At.p;At.p=u!==0&&8>u?u:8;var m=Et.T,E={};E.types=m!==null?m.types:null,Et.T=E,Hf(t,!1,n,a);try{var L=c(),W=Et.S;if(W!==null&&W(E,L),L!==null&&typeof L=="object"&&typeof L.then=="function"){var et=fy(L,r);zo(t,n,et,ii(t))}else zo(t,n,r,ii(t))}catch(dt){zo(t,n,{then:function(){},status:"rejected",reason:dt},ii())}finally{At.p=u,m!==null&&E.types!==null&&(m.types=E.types),Et.T=m}}function _y(){}function Bf(t,n,a,r){if(t.tag!==5)throw Error(s(476));var c=Pg(t).queue;Og(t,c,n,pe,a===null?_y:function(){return zg(t),a(r)})}function Pg(t){var n=t.memoizedState;if(n!==null)return n;n={memoizedState:pe,baseState:pe,baseQueue:null,queue:{pending:null,lanes:0,dispatch:null,lastRenderedReducer:la,lastRenderedState:pe},next:null};var a={};return n.next={memoizedState:a,baseState:a,baseQueue:null,queue:{pending:null,lanes:0,dispatch:null,lastRenderedReducer:la,lastRenderedState:a},next:null},t.memoizedState=n,t=t.alternate,t!==null&&(t.memoizedState=n),n}function zg(t){var n=Pg(t);n.next===null&&(n=t.alternate.memoizedState),zo(t,n.next.queue,{},ii())}function Ff(){return vn(Os)}function Ig(){return tn().memoizedState}function Bg(){return tn().memoizedState}function vy(t){for(var n=t.return;n!==null;){switch(n.tag){case 24:case 3:var a=ii();t=Pa(a);var r=za(n,t,a);r!==null&&(kn(r,n,a),Do(r,n,a)),n={cache:df()},t.payload=n;return}n=n.return}}function xy(t,n,a){var r=ii();a={lane:r,revertLane:0,gesture:null,action:a,hasEagerState:!1,eagerState:null,next:null},ic(t)?Hg(n,a):(a=af(t,n,a,r),a!==null&&(kn(a,t,r),Gg(a,n,r)))}function Fg(t,n,a){var r=ii();zo(t,n,a,r)}function zo(t,n,a,r){var c={lane:r,revertLane:0,gesture:null,action:a,hasEagerState:!1,eagerState:null,next:null};if(ic(t))Hg(n,c);else{var u=t.alternate;if(t.lanes===0&&(u===null||u.lanes===0)&&(u=n.lastRenderedReducer,u!==null))try{var m=n.lastRenderedState,E=u(m,a);if(c.hasEagerState=!0,c.eagerState=E,Jn(E,m))return Ol(t,n,c,0),Ge===null&&Ll(),!1}catch{}finally{}if(a=af(t,n,c,r),a!==null)return kn(a,t,r),Gg(a,n,r),!0}return!1}function Hf(t,n,a,r){if(r={lane:2,revertLane:Dh(),gesture:null,action:r,hasEagerState:!1,eagerState:null,next:null},ic(t)){if(n)throw Error(s(479))}else n=af(t,a,r,2),n!==null&&kn(n,t,2)}function ic(t){var n=t.alternate;return t===ce||n!==null&&n===ce}function Hg(t,n){ds=Kl=!0;var a=t.pending;a===null?n.next=n:(n.next=a.next,a.next=n),t.pending=n}function Gg(t,n,a){if((a&4194048)!==0){var r=n.lanes;r&=t.pendingLanes,a|=r,n.lanes=a,lt(t,a)}}var ac={readContext:vn,use:$l,useCallback:Ke,useContext:Ke,useEffect:Ke,useImperativeHandle:Ke,useLayoutEffect:Ke,useInsertionEffect:Ke,useMemo:Ke,useReducer:Ke,useRef:Ke,useState:Ke,useDebugValue:Ke,useDeferredValue:Ke,useTransition:Ke,useSyncExternalStore:Ke,useId:Ke,useHostTransitionStatus:Ke,useFormState:Ke,useActionState:Ke,useOptimistic:Ke,useMemoCache:Ke,useCacheRefresh:Ke,useEffectEvent:Ke},Vg={readContext:vn,use:$l,useCallback:function(t,n){return On().memoizedState=[t,n===void 0?null:n],t},useContext:vn,useEffect:bg,useImperativeHandle:function(t,n,a){a=a!=null?a.concat([t]):null,ec(4194308,4,wg.bind(null,n,t),a)},useLayoutEffect:function(t,n){return ec(4194308,4,t,n)},useInsertionEffect:function(t,n){ec(4,2,t,n)},useMemo:function(t,n){var a=On();n=n===void 0?null:n;var r=t();if(wr){dn(!0);try{t()}finally{dn(!1)}}return a.memoizedState=[r,n],r},useReducer:function(t,n,a){var r=On();if(a!==void 0){var c=a(n);if(wr){dn(!0);try{a(n)}finally{dn(!1)}}}else c=n;return r.memoizedState=r.baseState=c,t={pending:null,lanes:0,dispatch:null,lastRenderedReducer:t,lastRenderedState:c},r.queue=t,t=t.dispatch=xy.bind(null,ce,t),[r.memoizedState,t]},useRef:function(t){var n=On();return t={current:t},n.memoizedState=t},useState:function(t){t=Lf(t);var n=t.queue,a=Fg.bind(null,ce,n);return n.dispatch=a,[t.memoizedState,a]},useDebugValue:zf,useDeferredValue:function(t,n){var a=On();return If(a,t,n)},useTransition:function(){var t=Lf(!1);return t=Og.bind(null,ce,t.queue,!0,!1),On().memoizedState=t,[!1,t]},useSyncExternalStore:function(t,n,a){var r=ce,c=On();if(ge){if(a===void 0)throw Error(s(407));a=a()}else{if(a=n(),Ge===null)throw Error(s(349));(ye&127)!==0||cg(r,n,a)}c.memoizedState=a;var u={value:a,getSnapshot:n};return c.queue=u,bg(fg.bind(null,r,u,t),[t]),r.flags|=2048,ms(9,{destroy:void 0},ug.bind(null,r,u,a,n),null),a},useId:function(){var t=On(),n=Ge.identifierPrefix;if(ge){var a=Bi,r=Ii;a=(r&~(1<<32-bn(r)-1)).toString(32)+a,n="_"+n+"R_"+a,a=Ql++,0<a&&(n+="H"+a.toString(32)),n+="_"}else a=hy++,n="_"+n+"r_"+a.toString(32)+"_";return t.memoizedState=n},useHostTransitionStatus:Ff,useFormState:Sg,useActionState:Sg,useOptimistic:function(t){var n=On();n.memoizedState=n.baseState=t;var a={pending:null,lanes:0,dispatch:null,lastRenderedReducer:null,lastRenderedState:null};return n.queue=a,n=Hf.bind(null,ce,!0,a),a.dispatch=n,[t,n]},useMemoCache:Df,useCacheRefresh:function(){return On().memoizedState=vy.bind(null,ce)},useEffectEvent:function(t){var n=On(),a={impl:t};return n.memoizedState=a,function(){if((De&2)!==0)throw Error(s(440));return a.impl.apply(void 0,arguments)}}},kg={readContext:vn,use:$l,useCallback:Ug,useContext:vn,useEffect:Pf,useImperativeHandle:Dg,useInsertionEffect:Rg,useLayoutEffect:Cg,useMemo:Ng,useReducer:tc,useRef:Tg,useState:function(){return tc(la)},useDebugValue:zf,useDeferredValue:function(t,n){var a=tn();return Lg(a,Be.memoizedState,t,n)},useTransition:function(){var t=tc(la)[0],n=tn().memoizedState;return[typeof t=="boolean"?t:Po(t),n]},useSyncExternalStore:lg,useId:Ig,useHostTransitionStatus:Ff,useFormState:yg,useActionState:yg,useOptimistic:function(t,n){var a=tn();return pg(a,Be,t,n)},useMemoCache:Df,useCacheRefresh:Bg,useEffectEvent:Ag},Sy={readContext:vn,use:$l,useCallback:Ug,useContext:vn,useEffect:Pf,useImperativeHandle:Dg,useInsertionEffect:Rg,useLayoutEffect:Cg,useMemo:Ng,useReducer:Nf,useRef:Tg,useState:function(){return Nf(la)},useDebugValue:zf,useDeferredValue:function(t,n){var a=tn();return Be===null?If(a,t,n):Lg(a,Be.memoizedState,t,n)},useTransition:function(){var t=Nf(la)[0],n=tn().memoizedState;return[typeof t=="boolean"?t:Po(t),n]},useSyncExternalStore:lg,useId:Ig,useHostTransitionStatus:Ff,useFormState:Eg,useActionState:Eg,useOptimistic:function(t,n){var a=tn();return Be!==null?pg(a,Be,t,n):(a.baseState=t,[t,a.queue.dispatch])},useMemoCache:Df,useCacheRefresh:Bg,useEffectEvent:Ag};function Gf(t,n,a,r){n=t.memoizedState,a=a(r,n),a=a==null?n:O({},n,a),t.memoizedState=a,t.lanes===0&&(t.updateQueue.baseState=a)}var Vf={enqueueSetState:function(t,n,a){t=t._reactInternals;var r=ii(),c=Pa(r);c.payload=n,a!=null&&(c.callback=a),n=za(t,c,r),n!==null&&(kn(n,t,r),Do(n,t,r))},enqueueReplaceState:function(t,n,a){t=t._reactInternals;var r=ii(),c=Pa(r);c.tag=1,c.payload=n,a!=null&&(c.callback=a),n=za(t,c,r),n!==null&&(kn(n,t,r),Do(n,t,r))},enqueueForceUpdate:function(t,n){t=t._reactInternals;var a=ii(),r=Pa(a);r.tag=2,n!=null&&(r.callback=n),n=za(t,r,a),n!==null&&(kn(n,t,a),Do(n,t,a))}};function Xg(t,n,a,r,c,u,m){return t=t.stateNode,typeof t.shouldComponentUpdate=="function"?t.shouldComponentUpdate(r,u,m):n.prototype&&n.prototype.isPureReactComponent?!Mo(a,r)||!Mo(c,u):!0}function qg(t,n,a,r){t=n.state,typeof n.componentWillReceiveProps=="function"&&n.componentWillReceiveProps(a,r),typeof n.UNSAFE_componentWillReceiveProps=="function"&&n.UNSAFE_componentWillReceiveProps(a,r),n.state!==t&&Vf.enqueueReplaceState(n,n.state,null)}function Dr(t,n){var a=n;if("ref"in n){a={};for(var r in n)r!=="ref"&&(a[r]=n[r])}if(t=t.defaultProps){a===n&&(a=O({},a));for(var c in t)a[c]===void 0&&(a[c]=t[c])}return a}function Yg(t){Nl(t)}function Wg(t){console.error(t)}function jg(t){Nl(t)}function rc(t,n){try{var a=t.onUncaughtError;a(n.value,{componentStack:n.stack})}catch(r){setTimeout(function(){throw r})}}function Zg(t,n,a){try{var r=t.onCaughtError;r(a.value,{componentStack:a.stack,errorBoundary:n.tag===1?n.stateNode:null})}catch(c){setTimeout(function(){throw c})}}function kf(t,n,a){return a=Pa(a),a.tag=3,a.payload={element:null},a.callback=function(){rc(t,n)},a}function Kg(t){return t=Pa(t),t.tag=3,t}function Qg(t,n,a,r){var c=a.type.getDerivedStateFromError;if(typeof c=="function"){var u=r.value;t.payload=function(){return c(u)},t.callback=function(){Zg(n,a,r)}}var m=a.stateNode;m!==null&&typeof m.componentDidCatch=="function"&&(t.callback=function(){Zg(n,a,r),typeof c!="function"&&(Xa===null?Xa=new Set([this]):Xa.add(this));var E=r.stack;this.componentDidCatch(r.value,{componentStack:E!==null?E:""})})}function yy(t,n,a,r,c){if(a.flags|=32768,r!==null&&typeof r=="object"&&typeof r.then=="function"){if(n=a.alternate,n!==null&&Mr(n,a,c,!0),a=xn.current,a!==null){switch(a.tag){case 31:case 13:case 19:return Cn===null?Ac():a.alternate===null&&Qe===0&&(Qe=3),a.flags&=-257,a.flags|=65536,a.lanes=c,r===ql?a.flags|=16384:(n=a.updateQueue,n===null?a.updateQueue=new Set([r]):n.add(r),Rh(t,r,c)),!1;case 22:return a.flags|=65536,r===ql?a.flags|=16384:(n=a.updateQueue,n===null?(n={transitions:null,markerInstances:null,retryQueue:new Set([r])},a.updateQueue=n):(a=n.retryQueue,a===null?n.retryQueue=new Set([r]):a.add(r)),Rh(t,r,c)),!1}throw Error(s(435,a.tag))}return Rh(t,r,c),Ac(),!1}if(ge)return n=xn.current,n!==null?((n.flags&65536)===0&&(n.flags|=256),n.flags|=65536,n.lanes=c,r!==cf&&(t=Error(s(422),{cause:r}),bo(fi(t,a)))):(r!==cf&&(n=Error(s(423),{cause:r}),bo(fi(n,a))),t=t.current.alternate,t.flags|=65536,c&=-c,t.lanes|=c,r=fi(r,a),c=kf(t.stateNode,r,c),xf(t,c),Qe!==4&&(Qe=2)),!1;var u=Error(s(520),{cause:r});if(u=fi(u,a),Xo===null?Xo=[u]:Xo.push(u),Qe!==4&&(Qe=2),n===null)return!0;r=fi(r,a),a=n;do{switch(a.tag){case 3:return a.flags|=65536,t=c&-c,a.lanes|=t,t=kf(a.stateNode,r,t),xf(a,t),!1;case 1:if(n=a.type,u=a.stateNode,(a.flags&128)===0&&(typeof n.getDerivedStateFromError=="function"||u!==null&&typeof u.componentDidCatch=="function"&&(Xa===null||!Xa.has(u))))return a.flags|=65536,c&=-c,a.lanes|=c,c=Kg(c),Qg(c,t,a,r),xf(a,c),!1;break;case 22:if(a.memoizedState!==null)return a.flags|=65536,!1}a=a.return}while(a!==null);return!1}var Xf=Error(s(461)),an=!1;function cn(t,n,a,r){n.child=t===null?eg(n,null,a,r):Cr(n,t.child,a,r)}function Jg(t,n,a,r,c){a=a.render;var u=n.ref;if("ref"in r){var m={};for(var E in r)E!=="ref"&&(m[E]=r[E])}else m=r;return Er(n),r=Af(t,n,a,m,u,c),E=Rf(),t!==null&&!an?(Cf(t,n,c),ca(t,n,c)):(ge&&E&&Bl(n),n.flags|=1,cn(t,n,r,c),n.child)}function $g(t,n,a,r,c){if(t===null){var u=a.type;return typeof u=="function"&&!rf(u)&&u.defaultProps===void 0&&a.compare===null?(n.tag=15,n.type=u,t0(t,n,u,r,c)):(t=zl(a.type,null,r,n,n.mode,c),t.ref=n.ref,t.return=n,n.child=t)}if(u=t.child,!Jf(t,c)){var m=u.memoizedProps;if(a=a.compare,a=a!==null?a:Mo,a(m,r)&&t.ref===n.ref)return ca(t,n,c)}return n.flags|=1,t=ia(u,r),t.ref=n.ref,t.return=n,n.child=t}function t0(t,n,a,r,c){if(t!==null){var u=t.memoizedProps;if(Mo(u,r)&&t.ref===n.ref)if(an=!1,n.pendingProps=r=u,Jf(t,c))(t.flags&131072)!==0&&(an=!0);else return n.lanes=t.lanes,ca(t,n,c)}return qf(t,n,a,r,c)}function e0(t,n,a,r){var c=r.children,u=t!==null?t.memoizedState:null;if(t===null&&n.stateNode===null&&(n.stateNode={_visibility:1,_pendingMarkers:null,_retryCache:null,_transitions:null}),r.mode==="hidden"){if((n.flags&128)!==0){if(u=u!==null?u.baseLanes|a:a,t!==null){for(r=n.child=t.child,c=0;r!==null;)c=c|r.lanes|r.childLanes,r=r.sibling;r=c&~u}else r=0,n.child=null;return n0(t,n,u,a,r)}if((a&536870912)!==0)n.memoizedState={baseLanes:0,cachePool:null},t!==null&&kl(n,u!==null?u.cachePool:null),u!==null?ag(n,u):yf(),rg(n);else return r=n.lanes=536870912,n0(t,n,u!==null?u.baseLanes|a:a,a,r)}else u!==null?(kl(n,u.cachePool),ag(n,u),Fa(),n.memoizedState=null):(t!==null&&kl(n,null),yf(),Fa());return cn(t,n,c,a),n.child}function Io(t,n){return t!==null&&t.tag===22||n.stateNode!==null||(n.stateNode={_visibility:1,_pendingMarkers:null,_retryCache:null,_transitions:null}),n.sibling}function n0(t,n,a,r,c){var u=mf();return u=u===null?null:{parent:en._currentValue,pool:u},n.memoizedState={baseLanes:a,cachePool:u},t!==null&&kl(n,null),yf(),rg(n),t!==null&&Mr(t,n,r,!0),n.childLanes=c,null}function sc(t,n){return n=oc({mode:n.mode,children:n.children},t.mode),n.ref=t.ref,t.child=n,n.return=t,n}function i0(t,n,a){return Cr(n,t.child,null,a),t=sc(n,n.pendingProps),t.flags|=2,$n(n),n.memoizedState=null,t}function My(t,n,a){var r=n.pendingProps,c=(n.flags&128)!==0;if(n.flags&=-129,t===null){if(ge){if(r.mode==="hidden")return t=sc(n,r),n.lanes=536870912,t.memoizedState={baseLanes:0,cachePool:null},Io(null,t);if(Ef(n),(t=Ve)?(t=w_(t,pi),t=t!==null&&t.data==="&"?t:null,t!==null&&(n.memoizedState={dehydrated:t,treeContext:wa!==null?{id:Ii,overflow:Bi}:null,retryLane:536870912,hydrationErrors:null},a=Hm(t),a.return=n,n.child=a,pn=n,Ve=null)):t=null,t===null)throw Ua(n);return n.lanes=536870912,null}return sc(n,r)}var u=t.memoizedState;if(u!==null){var m=u.dehydrated;if(Ef(n),c)if(n.flags&256)n.flags&=-257,n=i0(t,n,a);else if(n.memoizedState!==null)n.child=t.child,n.flags|=128,n=null;else throw Error(s(558));else if(an||Mr(t,n,a,!1),c=(a&t.childLanes)!==0,an||c){if(Ia.current===null){if(r=Ge,r!==null&&(m=K(r,a),m!==0&&m!==u.retryLane))throw u.retryLane=m,vr(t,m),kn(r,t,m),Xf;Ac()}n=i0(t,n,a)}else t=u.treeContext,Ve=gi(m.nextSibling),pn=n,ge=!0,Da=null,pi=!1,t!==null&&km(n,t),n=sc(n,r),n.flags|=134221824;return n}return t=ia(t.child,{mode:r.mode,children:r.children}),t.ref=n.ref,n.child=t,t.return=n,t}function gs(t,n){var a=n.ref;if(a===null)t!==null&&t.ref!==null&&(n.flags|=4194816);else{if(typeof a!="function"&&typeof a!="object")throw Error(s(284));(t===null||t.ref!==a)&&(n.flags|=4194816)}}function qf(t,n,a,r,c){return Er(n),a=Af(t,n,a,r,void 0,c),r=Rf(),t!==null&&!an?(Cf(t,n,c),ca(t,n,c)):(ge&&r&&Bl(n),n.flags|=1,cn(t,n,a,c),n.child)}function a0(t,n,a,r,c,u){return Er(n),n.updateQueue=null,a=og(n,r,a,c),sg(t),r=Rf(),t!==null&&!an?(Cf(t,n,u),ca(t,n,u)):(ge&&r&&Bl(n),n.flags|=1,cn(t,n,a,u),n.child)}function r0(t,n,a,r,c){if(Er(n),n.stateNode===null){var u=ss,m=a.contextType;typeof m=="object"&&m!==null&&(u=vn(m)),u=new a(r,u),n.memoizedState=u.state!==null&&u.state!==void 0?u.state:null,u.updater=Vf,n.stateNode=u,u._reactInternals=n,u=n.stateNode,u.props=r,u.state=n.memoizedState,u.refs={},_f(n),m=a.contextType,u.context=typeof m=="object"&&m!==null?vn(m):ss,u.state=n.memoizedState,m=a.getDerivedStateFromProps,typeof m=="function"&&(Gf(n,a,m,r),u.state=n.memoizedState),typeof a.getDerivedStateFromProps=="function"||typeof u.getSnapshotBeforeUpdate=="function"||typeof u.UNSAFE_componentWillMount!="function"&&typeof u.componentWillMount!="function"||(m=u.state,typeof u.componentWillMount=="function"&&u.componentWillMount(),typeof u.UNSAFE_componentWillMount=="function"&&u.UNSAFE_componentWillMount(),m!==u.state&&Vf.enqueueReplaceState(u,u.state,null),No(n,r,u,c),Uo(),u.state=n.memoizedState),typeof u.componentDidMount=="function"&&(n.flags|=4194308),r=!0}else if(t===null){u=n.stateNode;var E=n.memoizedProps,L=Dr(a,E);u.props=L;var W=u.context,et=a.contextType;m=ss,typeof et=="object"&&et!==null&&(m=vn(et));var dt=a.getDerivedStateFromProps;et=typeof dt=="function"||typeof u.getSnapshotBeforeUpdate=="function",E=n.pendingProps!==E,et||typeof u.UNSAFE_componentWillReceiveProps!="function"&&typeof u.componentWillReceiveProps!="function"||(E||W!==m)&&qg(n,u,r,m),Oa=!1;var k=n.memoizedState;u.state=k,No(n,r,u,c),Uo(),W=n.memoizedState,E||k!==W||Oa?(typeof dt=="function"&&(Gf(n,a,dt,r),W=n.memoizedState),(L=Oa||Xg(n,a,L,r,k,W,m))?(et||typeof u.UNSAFE_componentWillMount!="function"&&typeof u.componentWillMount!="function"||(typeof u.componentWillMount=="function"&&u.componentWillMount(),typeof u.UNSAFE_componentWillMount=="function"&&u.UNSAFE_componentWillMount()),typeof u.componentDidMount=="function"&&(n.flags|=4194308)):(typeof u.componentDidMount=="function"&&(n.flags|=4194308),n.memoizedProps=r,n.memoizedState=W),u.props=r,u.state=W,u.context=m,r=L):(typeof u.componentDidMount=="function"&&(n.flags|=4194308),r=!1)}else{u=n.stateNode,vf(t,n),m=n.memoizedProps,et=Dr(a,m),u.props=et,dt=n.pendingProps,k=u.context,W=a.contextType,L=ss,typeof W=="object"&&W!==null&&(L=vn(W)),E=a.getDerivedStateFromProps,(W=typeof E=="function"||typeof u.getSnapshotBeforeUpdate=="function")||typeof u.UNSAFE_componentWillReceiveProps!="function"&&typeof u.componentWillReceiveProps!="function"||(m!==dt||k!==L)&&qg(n,u,r,L),Oa=!1,k=n.memoizedState,u.state=k,No(n,r,u,c),Uo();var $=n.memoizedState;m!==dt||k!==$||Oa||t!==null&&t.dependencies!==null&&Gl(t.dependencies)?(typeof E=="function"&&(Gf(n,a,E,r),$=n.memoizedState),(et=Oa||Xg(n,a,et,r,k,$,L)||t!==null&&t.dependencies!==null&&Gl(t.dependencies))?(W||typeof u.UNSAFE_componentWillUpdate!="function"&&typeof u.componentWillUpdate!="function"||(typeof u.componentWillUpdate=="function"&&u.componentWillUpdate(r,$,L),typeof u.UNSAFE_componentWillUpdate=="function"&&u.UNSAFE_componentWillUpdate(r,$,L)),typeof u.componentDidUpdate=="function"&&(n.flags|=4),typeof u.getSnapshotBeforeUpdate=="function"&&(n.flags|=1024)):(typeof u.componentDidUpdate!="function"||m===t.memoizedProps&&k===t.memoizedState||(n.flags|=4),typeof u.getSnapshotBeforeUpdate!="function"||m===t.memoizedProps&&k===t.memoizedState||(n.flags|=1024),n.memoizedProps=r,n.memoizedState=$),u.props=r,u.state=$,u.context=L,r=et):(typeof u.componentDidUpdate!="function"||m===t.memoizedProps&&k===t.memoizedState||(n.flags|=4),typeof u.getSnapshotBeforeUpdate!="function"||m===t.memoizedProps&&k===t.memoizedState||(n.flags|=1024),r=!1)}return u=r,gs(t,n),r=(n.flags&128)!==0,u||r?(u=n.stateNode,a=r&&typeof a.getDerivedStateFromError!="function"?null:u.render(),n.flags|=1,t!==null&&r?(n.child=Cr(n,t.child,null,c),n.child=Cr(n,null,a,c)):cn(t,n,a,c),n.memoizedState=u.state,t=n.child):t=ca(t,n,c),t}function s0(t,n,a,r){return Sr(),n.flags|=256,cn(t,n,a,r),n.child}var Yf={dehydrated:null,treeContext:null,retryLane:0,hydrationErrors:null};function Wf(t){return{baseLanes:t,cachePool:Zm()}}function jf(t,n,a){return t=t!==null?t.childLanes&~a:0,n&&(t|=ni),t}function o0(t,n,a){var r=n.pendingProps,c=!1,u=(n.flags&128)!==0,m;if((m=u)||(m=t!==null&&t.memoizedState===null?!1:(Sn.current&2)!==0),m&&(c=!0,n.flags&=-129),m=(n.flags&32)!==0,n.flags&=-33,t===null){if(ge){if(c?Ba(n):Fa(),(t=Ve)?(t=w_(t,pi),t=t!==null&&t.data!=="&"?t:null,t!==null&&(n.memoizedState={dehydrated:t,treeContext:wa!==null?{id:Ii,overflow:Bi}:null,retryLane:536870912,hydrationErrors:null},a=Hm(t),a.return=n,n.child=a,pn=n,Ve=null)):t=null,t===null)throw Ua(n);return Wh(t)?n.lanes=32:n.lanes=536870912,null}return u=r.children,r=r.fallback,c?(Fa(),c=n.mode,u=oc({mode:"hidden",children:u},c),r=xr(r,c,a,null),u.return=n,r.return=n,u.sibling=r,n.child=u,r=n.child,r.memoizedState=Wf(a),r.childLanes=jf(t,m,a),n.memoizedState=Yf,Io(null,r)):(Ba(n),Zf(n,u))}var E=t.memoizedState;if(E!==null){var L=E.dehydrated;if(L!==null)return Ey(t,n,u,m,r,L,E,a)}return c?(Fa(),c=r.fallback,u=n.mode,E=t.child,L=E.sibling,r=ia(E,{mode:"hidden",children:r.children}),r.subtreeFlags=E.subtreeFlags&1206910976,L!==null?c=ia(L,c):(c=xr(c,u,a,null),c.flags|=2),c.return=n,r.return=n,r.sibling=c,n.child=r,Io(null,r),r=n.child,c=t.child.memoizedState,c===null?c=Wf(a):(u=c.cachePool,u!==null?(E=en._currentValue,u=u.parent!==E?{parent:E,pool:E}:u):u=Zm(),c={baseLanes:c.baseLanes|a,cachePool:u}),r.memoizedState=c,r.childLanes=jf(t,m,a),n.memoizedState=Yf,Io(t.child,r)):(Ba(n),a=t.child,t=a.sibling,a=ia(a,{mode:"visible",children:r.children}),a.return=n,a.sibling=null,t!==null&&(m=n.deletions,m===null?(n.deletions=[t],n.flags|=16):m.push(t)),n.child=a,n.memoizedState=null,a)}function Zf(t,n){return n=oc({mode:"visible",children:n},t.mode),n.return=t,t.child=n}function oc(t,n){return t=Fn(22,t,null,n),t.lanes=0,t}function lc(t,n,a){return Cr(n,t.child,null,a),t=Zf(n,n.pendingProps.children),t.flags|=2,n.memoizedState=null,t}function Ey(t,n,a,r,c,u,m,E){if(a)return n.flags&256?(Ba(n),n.flags&=-257,lc(t,n,E)):n.memoizedState!==null?(Fa(),n.child=t.child,n.flags|=128,null):(Fa(),u=c.fallback,m=n.mode,c=oc({mode:"visible",children:c.children},m),u=xr(u,m,E,null),u.flags|=2,c.return=n,u.return=n,c.sibling=u,n.child=c,Cr(n,t.child,null,E),c=n.child,c.memoizedState=Wf(E),c.childLanes=jf(t,r,E),n.memoizedState=Yf,Io(null,c));if(Ba(n),Wh(u)){if(r=u.nextSibling&&u.nextSibling.dataset,r)var L=r.dgst;return r=L,r!==""&&(c=Error(s(419)),c.stack="",c.digest=r,bo({value:c,source:null,stack:null})),lc(t,n,E)}if(an||Mr(t,n,E,!1),r=(E&t.childLanes)!==0,an||r){if(Ia.current!==null)return lc(t,n,E);if(r=Ge,r!==null&&(c=K(r,E),c!==0&&c!==m.retryLane))throw m.retryLane=c,vr(t,c),kn(r,t,c),Xf;return Yh(u)||Ac(),lc(t,n,E)}return Yh(u)?(n.flags|=192,n.child=t.child,null):(t=m.treeContext,Ve=gi(u.nextSibling),pn=n,ge=!0,Da=null,pi=!1,t!==null&&km(n,t),n=Zf(n,c.children),n.flags|=134221824,n)}function l0(t,n,a){t.lanes|=n;var r=t.alternate;r!==null&&(r.lanes|=n),Hl(t.return,n,a)}function c0(t){for(var n=null;t!==null;){var a=t.alternate;a!==null&&Zl(a)===null&&(n=t),t=t.sibling}return n}function cc(t,n,a,r,c,u){var m=t.memoizedState;m===null?t.memoizedState={isBackwards:n,rendering:null,renderingStartTime:0,last:r,tail:a,tailMode:c,treeForkCount:u}:(m.isBackwards=n,m.rendering=null,m.renderingStartTime=0,m.last=r,m.tail=a,m.tailMode=c,m.treeForkCount=u)}function Kf(t){var n=t.child;for(t.child=null;n!==null;){var a=n.sibling;n.sibling=t.child,t.child=n,n=a}}function Qf(t,n,a){var r=n.pendingProps,c=r.revealOrder,u=r.tail;r=r.children;var m=Sn.current;if(n.flags&128)return Lo(n,m),null;var E=(m&2)!==0;if(E?(m=m&1|2,n.flags|=128):m&=1,Lo(n,m),c==="backwards"&&t!==null?(Kf(t),cn(t,n,r,a),Kf(t)):cn(t,n,r,a),r=ge?To:0,!E&&t!==null&&(t.flags&128)!==0)t:for(t=n.child;t!==null;){if(t.tag===13)t.memoizedState!==null&&l0(t,a,n);else if(t.tag===19)l0(t,a,n);else if(t.child!==null){t.child.return=t,t=t.child;continue}if(t===n)break t;for(;t.sibling===null;){if(t.return===null||t.return===n)break t;t=t.return}t.sibling.return=t.return,t=t.sibling}switch(c){case"backwards":a=c0(n.child),a===null?(c=n.child,n.child=null):(c=a.sibling,a.sibling=null,Kf(n)),cc(n,!0,c,null,u,r);break;case"unstable_legacy-backwards":for(a=null,c=n.child,n.child=null;c!==null;){if(t=c.alternate,t!==null&&Zl(t)===null){n.child=c;break}t=c.sibling,c.sibling=a,a=c,c=t}cc(n,!0,a,null,u,r);break;case"together":cc(n,!1,null,null,void 0,r);break;case"independent":n.memoizedState=null;break;default:a=c0(n.child),a===null?(c=n.child,n.child=null):(c=a.sibling,a.sibling=null),cc(n,!1,c,a,u,r)}return n.child}function u0(t,n,a){var r=n.pendingProps;return Na(n,n.type,r.value),cn(t,n,r.children,a),n.child}function ca(t,n,a){if(t!==null&&(n.dependencies=t.dependencies),ka|=n.lanes,(a&n.childLanes)===0)if(t!==null){if(Mr(t,n,a,!1),(a&n.childLanes)===0)return null}else return null;if(t!==null&&n.child!==t.child)throw Error(s(153));if(n.child!==null){for(t=n.child,a=ia(t,t.pendingProps),n.child=a,a.return=n;t.sibling!==null;)t=t.sibling,a=a.sibling=ia(t,t.pendingProps),a.return=n;a.sibling=null}return n.child}function Jf(t,n){return(t.lanes&n)!==0?!0:(t=t.dependencies,!!(t!==null&&Gl(t)))}function Ty(t,n,a){switch(n.tag){case 3:J(n,n.stateNode.containerInfo),Na(n,en,t.memoizedState.cache),Sr();break;case 27:case 5:xt(n);break;case 4:J(n,n.stateNode.containerInfo);break;case 10:Na(n,n.type,n.memoizedProps.value);break;case 31:if(n.memoizedState!==null)return n.flags|=128,Ef(n),null;break;case 13:var r=n.memoizedState;if(r!==null){if(r.dehydrated!==null)return Ba(n),n.flags|=128,null;r=Mr(t,n,a,!1);var c=n.child.childLanes;return r||(a&c)!==0?o0(t,n,a):(Ba(n),t=ca(t,n,a),t!==null?t.sibling:null)}Ba(n);break;case 19:if(n.flags&128)return Qf(t,n,a);if(c=(t.flags&128)!==0,r=(a&n.childLanes)!==0,r||(Mr(t,n,a,!1),r=(a&n.childLanes)!==0),c){if(r)return Qf(t,n,a);n.flags|=128}if(c=n.memoizedState,c!==null&&(c.rendering=null,c.tail=null,c.lastEffect=null),Lo(n,Sn.current),r)break;return null;case 22:return n.lanes=0,e0(t,n,a,n.pendingProps);case 24:Na(n,en,t.memoizedState.cache)}return ca(t,n,a)}function f0(t,n,a){if(t!==null)if(t.memoizedProps!==n.pendingProps)an=!0;else{if(!Jf(t,a)&&(n.flags&128)===0)return an=!1,Ty(t,n,a);an=(t.flags&131072)!==0}else an=!1,ge&&(n.flags&1048576)!==0&&Vm(n,To,n.index);switch(n.lanes=0,n.tag){case 16:t:{var r=n.pendingProps;if(t=Ar(n.elementType),n.type=t,typeof t=="function")rf(t)?(r=Dr(t,r),n.tag=1,n=r0(null,n,t,r,a)):(n.tag=0,n=qf(null,n,t,r,a));else{if(t!=null){var c=t.$$typeof;if(c===q){n.tag=11,n=Jg(null,n,t,r,a);break t}else if(c===St){n.tag=14,n=$g(null,n,t,r,a);break t}else if(c===st){n.tag=10,n.type=t,n=u0(null,n,a);break t}}throw n=Ct(t)||t,Error(s(306,n,""))}}return n;case 0:return qf(t,n,n.type,n.pendingProps,a);case 1:return r=n.type,c=Dr(r,n.pendingProps),r0(t,n,r,c,a);case 3:t:{if(J(n,n.stateNode.containerInfo),t===null)throw Error(s(387));r=n.pendingProps;var u=n.memoizedState;c=u.element,vf(t,n),No(n,r,null,a);var m=n.memoizedState;if(r=m.cache,Na(n,en,r),r!==u.cache&&hf(n,[en],a,!0),Uo(),r=m.element,u.isDehydrated)if(u={element:r,isDehydrated:!1,cache:m.cache},n.updateQueue.baseState=u,n.memoizedState=u,n.flags&256){n=s0(t,n,r,a);break t}else if(r!==c){c=fi(Error(s(424)),n),bo(c),n=s0(t,n,r,a);break t}else{switch(t=n.stateNode.containerInfo,t.nodeType){case 9:t=t.body;break;default:t=t.nodeName==="HTML"?t.ownerDocument.body:t}for(Ve=gi(t.firstChild),pn=n,ge=!0,Da=null,pi=!0,a=eg(n,null,r,a),n.child=a;a;)a.flags=a.flags&-3|134221824,a=a.sibling}else{if(Sr(),r===c){n=ca(t,n,a);break t}cn(t,n,r,a)}n=n.child}return n;case 26:return gs(t,n),t===null?(a=z_(n.type,null,n.pendingProps,null))?n.memoizedState=a:ge||(n.stateNode=m_(n.type,n.pendingProps,N.current,n)):n.memoizedState=z_(n.type,t.memoizedProps,n.pendingProps,t.memoizedState),null;case 27:return xt(n),t===null&&ge&&(r=n.stateNode=N_(n.type,n.pendingProps,N.current),pn=n,pi=!0,c=Ve,Wa(n.type)?(jh=c,Ve=gi(r.firstChild)):Ve=c),cn(t,n,n.pendingProps.children,a),gs(t,n),t===null&&(n.flags|=4194304),n.child;case 5:return t===null&&ge&&((c=r=Ve)&&(r=vM(r,n.type,n.pendingProps,pi),r!==null?(n.stateNode=r,pn=n,Ve=gi(r.firstChild),pi=!1,c=!0):c=!1),c||Ua(n)),xt(n),c=n.type,u=n.pendingProps,m=t!==null?t.memoizedProps:null,r=u.children,Fh(c,u)?r=null:m!==null&&Fh(c,m)&&(n.flags|=32),n.memoizedState!==null&&(c=Af(t,n,dy,null,null,a),Os._currentValue=c),gs(t,n),cn(t,n,r,a),n.child;case 6:return t===null&&ge&&((t=a=Ve)&&(a=xM(a,n.pendingProps,pi),a!==null?(n.stateNode=a,pn=n,Ve=null,t=!0):t=!1),t||Ua(n)),null;case 13:return o0(t,n,a);case 4:return J(n,n.stateNode.containerInfo),r=n.pendingProps,t===null?n.child=Cr(n,null,r,a):cn(t,n,r,a),n.child;case 11:return Jg(t,n,n.type,n.pendingProps,a);case 7:return r=n.pendingProps,gs(t,n),cn(t,n,r,a),n.child;case 8:return cn(t,n,n.pendingProps.children,a),n.child;case 12:return cn(t,n,n.pendingProps.children,a),n.child;case 10:return u0(t,n,a);case 9:return c=n.type._context,r=n.pendingProps.children,Er(n),c=vn(c),r=r(c),n.flags|=1,cn(t,n,r,a),n.child;case 14:return $g(t,n,n.type,n.pendingProps,a);case 15:return t0(t,n,n.type,n.pendingProps,a);case 19:return Qf(t,n,a);case 31:return My(t,n,a);case 22:return e0(t,n,a,n.pendingProps);case 24:return Er(n),r=vn(en),t===null?(c=mf(),c===null&&(c=Ge,u=df(),c.pooledCache=u,u.refCount++,u!==null&&(c.pooledCacheLanes|=a),c=u),n.memoizedState={parent:r,cache:c},_f(n),Na(n,en,c)):((t.lanes&a)!==0&&(vf(t,n),No(n,null,null,a),Uo()),c=t.memoizedState,u=n.memoizedState,c.parent!==r?(c={parent:r,cache:r},n.memoizedState=c,n.lanes===0&&(n.memoizedState=n.updateQueue.baseState=c),Na(n,en,r)):(r=u.cache,Na(n,en,r),r!==c.cache&&hf(n,[en],a,!0))),cn(t,n,n.pendingProps.children,a),n.child;case 30:return n.stateNode===null&&(n.stateNode={autoName:null,paired:null,clones:null,ref:null}),r=n.pendingProps,r.name!=null&&r.name!=="auto"?n.flags|=t===null?18882560:18874368:ge&&Bl(n),t!==null&&t.memoizedProps.name!==r.name?n.flags|=4194816:gs(t,n),cn(t,n,r.children,a),n.child;case 29:throw n.pendingProps}throw Error(s(156,n.tag))}function ua(t){t.flags|=4}function $f(t,n,a,r,c){var u;if((u=(t.mode&32)!==0)&&(u=a===null?H_(n,r):H_(n,r)&&(r.src!==a.src||r.srcSet!==a.srcSet)),u){if(t.flags|=16777216,(c&335544128)===c)if(t.stateNode.complete)t.flags|=8192;else if(Y0())t.flags|=8192;else throw Rr=ql,gf}else t.flags&=-16777217}function h0(t,n){if(n.type!=="stylesheet"||(n.state.loading&4)!==0)t.flags&=-16777217;else if(t.flags|=16777216,!G_(n))if(Y0())t.flags|=8192;else throw Rr=ql,gf}function uc(t,n){n!==null&&(t.flags|=4),t.flags&16384&&(n=t.tag!==22?yl():536870912,t.lanes|=n,ys|=n)}function Bo(t,n){if(!ge)switch(t.tailMode){case"visible":break;case"collapsed":for(var a=t.tail,r=null;a!==null;)a.alternate!==null&&(r=a),a=a.sibling;r===null?n||t.tail===null?t.tail=null:t.tail.sibling=null:r.sibling=null;break;default:for(n=t.tail,a=null;n!==null;)n.alternate!==null&&(a=n),n=n.sibling;a===null?t.tail=null:a.sibling=null}}function ke(t){var n=t.alternate!==null&&t.alternate.child===t.child,a=0,r=0;if(n)for(var c=t.child;c!==null;)a|=c.lanes|c.childLanes,r|=c.subtreeFlags&1206910976,r|=c.flags&1206910976,c.return=t,c=c.sibling;else for(c=t.child;c!==null;)a|=c.lanes|c.childLanes,r|=c.subtreeFlags,r|=c.flags,c.return=t,c=c.sibling;return t.subtreeFlags|=r,t.childLanes=a,n}function by(t,n,a){var r=n.pendingProps;switch(lf(n),n.tag){case 16:case 15:case 0:case 11:case 7:case 8:case 12:case 9:case 14:return ke(n),null;case 1:return ke(n),null;case 3:return a=n.stateNode,r=null,t!==null&&(r=t.memoizedState.cache),n.memoizedState.cache!==r&&(n.flags|=2048),sa(en),pt(),a.pendingContext&&(a.context=a.pendingContext,a.pendingContext=null),(t===null||t.child===null)&&(cs(n)?ua(n):t===null||t.memoizedState.isDehydrated&&(n.flags&256)===0||(n.flags|=1024,uf())),ke(n),null;case 26:var c=n.type,u=n.memoizedState;return t===null?(ua(n),u!==null?(ke(n),h0(n,u)):(ke(n),$f(n,c,null,r,a))):u?u!==t.memoizedState?(ua(n),ke(n),h0(n,u)):(ke(n),n.flags&=-16777217):(t=t.memoizedProps,t!==r&&ua(n),ke(n),$f(n,c,t,r,a)),null;case 27:if(mt(n),a=N.current,c=n.type,t!==null&&n.stateNode!=null)t.memoizedProps!==r&&ua(n);else{if(!r){if(n.stateNode===null)throw Error(s(166));return ke(n),n.subtreeFlags&=-33554433,null}t=he.current,cs(n)?Xm(n):(t=N_(c,r,a),n.stateNode=t,ua(n))}return ke(n),n.subtreeFlags&=-33554433,null;case 5:if(mt(n),c=n.type,t!==null&&n.stateNode!=null)t.memoizedProps!==r&&ua(n);else{if(!r){if(n.stateNode===null)throw Error(s(166));return ke(n),n.subtreeFlags&=-33554433,null}if(u=he.current,cs(n))Xm(n);else{var m=Zo(N.current);switch(u){case 1:u=m.createElementNS("http://www.w3.org/2000/svg",c);break;case 2:u=m.createElementNS("http://www.w3.org/1998/Math/MathML",c);break;default:switch(c){case"svg":u=m.createElementNS("http://www.w3.org/2000/svg",c);break;case"math":u=m.createElementNS("http://www.w3.org/1998/Math/MathML",c);break;case"script":u=m.createElement("div"),u.innerHTML="<script><\/script>",u=u.removeChild(u.firstChild);break;case"select":u=typeof r.is=="string"?m.createElement("select",{is:r.is}):m.createElement("select"),r.multiple?u.multiple=!0:r.size&&(u.size=r.size);break;default:u=typeof r.is=="string"?m.createElement(c,{is:r.is}):m.createElement(c)}}u[Kt]=n,u[Bt]=r;t:for(m=n.child;m!==null;){if(m.tag===5||m.tag===6)u.appendChild(m.stateNode);else if(m.tag!==4&&m.tag!==27&&m.child!==null){m.child.return=m,m=m.child;continue}if(m===n)break t;for(;m.sibling===null;){if(m.return===null||m.return===n)break t;m=m.return}m.sibling.return=m.return,m=m.sibling}n.stateNode=u;t:switch(Mn(u,c,r),c){case"button":case"input":case"select":case"textarea":r=!!r.autoFocus;break t;case"img":r=!0;break t;default:r=!1}r&&ua(n)}}return ke(n),n.subtreeFlags&=-33554433,$f(n,n.type,t===null?null:t.memoizedProps,n.pendingProps,a),null;case 6:if(t&&n.stateNode!=null)t.memoizedProps!==r&&ua(n);else{if(typeof r!="string"&&n.stateNode===null)throw Error(s(166));if(t=N.current,cs(n)){if(t=n.stateNode,a=n.memoizedProps,r=null,c=pn,c!==null)switch(c.tag){case 27:case 5:r=c.memoizedProps}t[Kt]=n,t=!!(t.nodeValue===a||r!==null&&r.suppressHydrationWarning===!0||f_(t.nodeValue,a)),t||Ua(n,!0)}else t=Zo(t).createTextNode(r),t[Kt]=n,n.stateNode=t}return ke(n),null;case 31:if(a=n.memoizedState,t===null||t.memoizedState!==null){if(r=cs(n),a!==null){if(t===null){if(!r)throw Error(s(318));if(t=n.memoizedState,t=t!==null?t.dehydrated:null,!t)throw Error(s(557));t[Kt]=n}else Sr(),(n.flags&128)===0&&(n.memoizedState=null),n.flags|=4;ke(n),t=!1}else a=uf(),t!==null&&t.memoizedState!==null&&(t.memoizedState.hydrationErrors=a),t=!0;if(!t)return n.flags&256?($n(n),n):($n(n),null);if((n.flags&128)!==0)throw Error(s(558))}return ke(n),null;case 13:if(r=n.memoizedState,t===null||t.memoizedState!==null&&t.memoizedState.dehydrated!==null){if(c=cs(n),r!==null&&r.dehydrated!==null){if(t===null){if(!c)throw Error(s(318));if(c=n.memoizedState,c=c!==null?c.dehydrated:null,!c)throw Error(s(317));c[Kt]=n}else Sr(),(n.flags&128)===0&&(n.memoizedState=null),n.flags|=4;ke(n),c=!1}else c=uf(),t!==null&&t.memoizedState!==null&&(t.memoizedState.hydrationErrors=c),c=!0;if(!c)return n.flags&256?($n(n),n):($n(n),null)}return $n(n),(n.flags&128)!==0?(n.lanes=a,n):(a=r!==null,t=t!==null&&t.memoizedState!==null,a&&(r=n.child,c=null,r.alternate!==null&&r.alternate.memoizedState!==null&&r.alternate.memoizedState.cachePool!==null&&(c=r.alternate.memoizedState.cachePool.pool),u=null,r.memoizedState!==null&&r.memoizedState.cachePool!==null&&(u=r.memoizedState.cachePool.pool),u!==c&&(r.flags|=2048)),a!==t&&a&&(n.child.flags|=8192),uc(n,n.updateQueue),ke(n),null);case 4:return pt(),t===null&&Oh(n.stateNode.containerInfo),n.flags|=67108864,ke(n),null;case 10:return sa(n.type),ke(n),null;case 19:if(Tf(n),r=n.memoizedState,r===null)return ke(n),null;if(c=(n.flags&128)!==0,u=r.rendering,u===null)if(c)Bo(r,!1);else{if(Qe!==0||t!==null&&(t.flags&128)!==0)for(t=n.child;t!==null;){if(u=Zl(t),u!==null){for(n.flags|=128,Bo(r,!1),t=u.updateQueue,n.updateQueue=t,uc(n,t),n.subtreeFlags=0,t=a,a=n.child;a!==null;)Fm(a,t),a=a.sibling;return Lo(n,Sn.current&1|2),ge&&aa(n,r.treeForkCount),n.child}t=t.sibling}r.tail!==null&&V()>Mc&&(n.flags|=128,c=!0,Bo(r,!1),n.lanes=4194304)}else{if(!c)if(t=Zl(u),t!==null){if(n.flags|=128,c=!0,t=t.updateQueue,n.updateQueue=t,uc(n,t),Bo(r,!0),r.tail===null&&r.tailMode!=="collapsed"&&r.tailMode!=="visible"&&!u.alternate&&!ge)return ke(n),null}else 2*V()-r.renderingStartTime>Mc&&a!==536870912&&(n.flags|=128,c=!0,Bo(r,!1),n.lanes=4194304);r.isBackwards?(u.sibling=n.child,n.child=u):(t=r.last,t!==null?t.sibling=u:n.child=u,r.last=u)}if(r.tail!==null){t=r.tail;t:{for(a=t;a!==null;){if(a.alternate!==null){a=!1;break t}a=a.sibling}a=!0}return r.rendering=t,r.tail=t.sibling,r.renderingStartTime=V(),t.sibling=null,u=Sn.current,u=c?u&1|2:u&1,r.tailMode==="visible"||r.tailMode==="collapsed"||!a||ge?Lo(n,u):(a=u,Rt(xn,n),Rt(Sn,a),Cn===null&&(Cn=n)),ge&&aa(n,r.treeForkCount),t}return ke(n),null;case 22:case 23:return $n(n),Mf(),r=n.memoizedState!==null,t!==null?t.memoizedState!==null!==r&&(n.flags|=8192):r&&(n.flags|=8192),r?(a&536870912)!==0&&(n.flags&128)===0&&(ke(n),n.subtreeFlags&6&&(n.flags|=8192)):ke(n),a=n.updateQueue,a!==null&&uc(n,a.retryQueue),a=null,t!==null&&t.memoizedState!==null&&t.memoizedState.cachePool!==null&&(a=t.memoizedState.cachePool.pool),r=null,n.memoizedState!==null&&n.memoizedState.cachePool!==null&&(r=n.memoizedState.cachePool.pool),r!==a&&(n.flags|=2048),t!==null&&Jt(br),null;case 24:return a=null,t!==null&&(a=t.memoizedState.cache),n.memoizedState.cache!==a&&(n.flags|=2048),sa(en),ke(n),null;case 25:return null;case 30:return n.flags|=33554432,ke(n),null}throw Error(s(156,n.tag))}function Ay(t,n){switch(lf(n),n.tag){case 1:return t=n.flags,t&65536?(n.flags=t&-65537|128,n):null;case 3:return sa(en),pt(),t=n.flags,(t&65536)!==0&&(t&128)===0?(n.flags=t&-65537|128,n):null;case 26:case 27:case 5:return mt(n),null;case 31:if(n.memoizedState!==null){if($n(n),n.alternate===null)throw Error(s(340));Sr()}return t=n.flags,t&65536?(n.flags=t&-65537|128,n):null;case 13:if($n(n),t=n.memoizedState,t!==null&&t.dehydrated!==null){if(n.alternate===null)throw Error(s(340));Sr()}return t=n.flags,t&65536?(n.flags=t&-65537|128,n):null;case 19:return Tf(n),t=n.flags,t&65536?(n.flags=t&-65537|128,t=n.memoizedState,t!==null&&(t.rendering=null,t.tail=null),n.flags|=4,n):null;case 4:return pt(),null;case 10:return sa(n.type),null;case 22:case 23:return $n(n),Mf(),t!==null&&Jt(br),t=n.flags,t&65536?(n.flags=t&-65537|128,n):null;case 24:return sa(en),null;case 25:return null;default:return null}}function d0(t,n){switch(lf(n),n.tag){case 3:sa(en),pt();break;case 26:case 27:case 5:mt(n);break;case 4:pt();break;case 31:n.memoizedState!==null&&$n(n);break;case 13:$n(n);break;case 19:Tf(n);break;case 10:sa(n.type);break;case 22:case 23:$n(n),Mf(),t!==null&&Jt(br);break;case 24:sa(en)}}function Fo(t,n){try{var a=n.updateQueue,r=a!==null?a.lastEffect:null;if(r!==null){var c=r.next;a=c;do{if((a.tag&t)===t){r=void 0;var u=a.create,m=a.inst;r=u(),m.destroy=r}a=a.next}while(a!==c)}}catch(E){Pe(n,n.return,E)}}function Ha(t,n,a){try{var r=n.updateQueue,c=r!==null?r.lastEffect:null;if(c!==null){var u=c.next;r=u;do{if((r.tag&t)===t){var m=r.inst,E=m.destroy;if(E!==void 0){m.destroy=void 0,c=n;var L=a,W=E;try{W()}catch(et){Pe(c,L,et)}}}r=r.next}while(r!==u)}}catch(et){Pe(n,n.return,et)}}function p0(t){var n=t.updateQueue;if(n!==null){var a=t.stateNode;try{ig(n,a)}catch(r){Pe(t,t.return,r)}}}function m0(t,n,a){a.props=Dr(t.type,t.memoizedProps),a.state=t.memoizedState;try{a.componentWillUnmount()}catch(r){Pe(t,n,r)}}function Fi(t,n){try{var a=t.ref;if(a!==null){switch(t.tag){case 26:case 27:case 5:var r=t.stateNode;break;case 30:var c=t.stateNode,u=ea(t.memoizedProps,c);(c.ref===null||c.ref.name!==u)&&(c.ref=M_(u)),r=c.ref;break;case 7:if(t.stateNode===null){var m=new ai(t);g(t.child,!1,gM,m,void 0,void 0),t.stateNode=m}r=t.stateNode;break;default:r=t.stateNode}typeof a=="function"?t.refCleanup=a(r):a.current=r}}catch(E){Pe(t,n,E)}}function yn(t,n){var a=t.ref,r=t.refCleanup;if(a!==null)if(typeof r=="function")try{r()}catch(c){Pe(t,n,c)}finally{t.refCleanup=null,t=t.alternate,t!=null&&(t.refCleanup=null)}else if(typeof a=="function")try{a(null)}catch(c){Pe(t,n,c)}else a.current=null}function fc(t,n){if((t.tag===5||t.tag===27||t.tag===6)&&t.alternate===null&&n!==null)for(var a=0;a<n.length;a++)C_(t.stateNode,n[a])}function g0(t){for(var n=t.return;n!==null&&(eh(n)&&C_(t.stateNode,n.stateNode),!th(n));)n=n.return}function Ho(t){for(var n=t.return;n!==null&&(eh(n)&&_M(t.stateNode,n.stateNode),!th(n));)n=n.return}function th(t){return t.tag===5||t.tag===3||t.tag===27}function eh(t){return t&&t.tag===7&&t.stateNode!==null}function nh(t){var n=t.type,a=t.memoizedProps,r=t.stateNode;try{t:switch(n){case"button":case"input":case"select":case"textarea":a.autoFocus&&r.focus();break t;case"img":a.src?r.src=a.src:a.srcSet&&(r.srcset=a.srcSet)}}catch(c){Pe(t,t.return,c)}}function ih(t,n,a){try{var r=t.stateNode;Jy(r,t.type,a,n),r[Bt]=n}catch(c){Pe(t,t.return,c)}}function _0(t){return t.tag===5||t.tag===3||t.tag===26||t.tag===27&&Wa(t.type)||t.tag===4}function ah(t){t:for(;;){for(;t.sibling===null;){if(t.return===null||_0(t.return))return null;t=t.return}for(t.sibling.return=t.return,t=t.sibling;t.tag!==5&&t.tag!==6&&t.tag!==18;){if(t.tag===27&&Wa(t.type)||t.flags&2||t.child===null||t.tag===4)continue t;t.child.return=t,t=t.child}if(!(t.flags&2))return t.stateNode}}function rh(t,n,a,r){var c=t.tag;if(c===5||c===6)c=t.stateNode,n?(a.nodeType===9?a.body:a.nodeName==="HTML"?a.ownerDocument.body:a).insertBefore(c,n):(n=a.nodeType===9?a.body:a.nodeName==="HTML"?a.ownerDocument.body:a,n.appendChild(c),a=a._reactRootContainer,a!=null||n.onclick!==null||(n.onclick=zi)),fc(t,r),we=!0;else if(c!==4&&(c===27&&(fc(t,r),r=null,Wa(t.type)&&(a=t.stateNode,n=null)),t=t.child,t!==null))for(rh(t,n,a,r),t=t.sibling;t!==null;)rh(t,n,a,r),t=t.sibling}function hc(t,n,a,r){var c=t.tag;if(c===5||c===6)c=t.stateNode,n?a.insertBefore(c,n):a.appendChild(c),fc(t,r),we=!0;else if(c!==4&&(c===27&&(fc(t,r),r=null,Wa(t.type)&&(a=t.stateNode)),t=t.child,t!==null))for(hc(t,n,a,r),t=t.sibling;t!==null;)hc(t,n,a,r),t=t.sibling}function v0(t){var n=t.stateNode,a=t.memoizedProps;try{for(var r=t.type,c=n.attributes;c.length;)n.removeAttributeNode(c[0]);Mn(n,r,a),n[Kt]=t,n[Bt]=a}catch(u){Pe(t,t.return,u)}}var dc=!1,ti=null;function x0(t){(t.tag===30||(t.subtreeFlags&33554432)!==0)&&(dc=!0)}var Hi=null;function S0(){var t=Hi;return Hi=null,t}var Hn=0;function _s(t,n,a,r,c){return Hn=0,y0(t.child,n,a,r,c)}function y0(t,n,a,r,c){for(var u=!1;t!==null;){if(t.tag===5){var m=t.stateNode;if(r!==null){var E=Vh(m);r.push(E),E.view&&(u=!0)}else u||Vh(m).view&&(u=!0);dc=!0,S_(m,Hn===0?n:n+"_"+Hn,a),Hn++}else(t.tag!==22||t.memoizedState===null)&&(t.tag===30&&c||y0(t.child,n,a,r,c)&&(u=!0));t=t.sibling}return u}function Gi(t,n){for(;t!==null;)t.tag===5?y_(t.stateNode,t.memoizedProps):(t.tag!==22||t.memoizedState===null)&&(t.tag===30&&n||Gi(t.child,n)),t=t.sibling}function pc(t){if((t.subtreeFlags&18874368)!==0)for(t=t.child;t!==null;){if((t.tag!==22||t.memoizedState===null)&&(pc(t),t.tag===30&&(t.flags&18874368)!==0&&t.stateNode.paired)){var n=t.memoizedProps;if(n.name==null||n.name==="auto")throw Error(s(544));var a=n.name;n=na(n.default,n.share),n!=="none"&&(_s(t,a,n,null,!1)||Gi(t.child,!1))}t=t.sibling}}function sh(t,n){if(t.tag===30){var a=t.stateNode,r=t.memoizedProps,c=ea(r,a),u=na(r.default,a.paired?r.share:r.enter);u!=="none"?_s(t,c,u,null,!1)?(pc(t),a.paired||n||bs(t,r.onEnter)):Gi(t.child,!1):pc(t)}else if((t.subtreeFlags&33554432)!==0)for(t=t.child;t!==null;)sh(t,n),t=t.sibling;else pc(t)}function oh(t){if(ti!==null&&ti.size!==0){var n=ti;if((t.subtreeFlags&18874368)!==0)for(t=t.child;t!==null;){if(t.tag!==22||t.memoizedState===null){if(t.tag===30&&(t.flags&18874368)!==0){var a=t.memoizedProps,r=a.name;if(r!=null&&r!=="auto"){var c=n.get(r);if(c!==void 0){var u=na(a.default,a.share);if(u!=="none"&&(_s(t,r,u,null,!1)?(u=t.stateNode,c.paired=u,u.paired=c,bs(t,a.onShare)):Gi(t.child,!1)),n.delete(r),n.size===0)break}}}oh(t)}t=t.sibling}}}function lh(t){if(t.tag===30){var n=t.memoizedProps,a=ea(n,t.stateNode),r=ti!==null?ti.get(a):void 0,c=na(n.default,r!==void 0?n.share:n.exit);c!=="none"&&(_s(t,a,c,null,!1)?r!==void 0?(c=t.stateNode,r.paired=c,c.paired=r,ti.delete(a),bs(t,n.onShare)):bs(t,n.onExit):Gi(t.child,!1)),ti!==null&&oh(t)}else if((t.subtreeFlags&33554432)!==0)for(t=t.child;t!==null;)lh(t),t=t.sibling;else ti!==null&&oh(t)}function M0(t){for(t=t.child;t!==null;){if(t.tag===30){var n=t.memoizedProps,a=ea(n,t.stateNode);n=na(n.default,n.update),t.flags&=-5,n!=="none"&&_s(t,a,n,t.memoizedState=[],!1)}else(t.subtreeFlags&33554432)!==0&&M0(t);t=t.sibling}}function ch(t){if((t.subtreeFlags&18874368)!==0)for(t=t.child;t!==null;){if(t.tag!==22||t.memoizedState===null){if(t.tag===30&&(t.flags&18874368)!==0){var n=t.stateNode;n.paired!==null&&(n.paired=null,Gi(t.child,!1))}ch(t)}t=t.sibling}}function mc(t){if(t.tag===30)t.stateNode.paired=null,Gi(t.child,!1),ch(t);else if((t.subtreeFlags&33554432)!==0)for(t=t.child;t!==null;)mc(t),t=t.sibling;else ch(t)}function E0(t){for(t=t.child;t!==null;)t.tag===30?Gi(t.child,!1):(t.subtreeFlags&33554432)!==0&&E0(t),t=t.sibling}function uh(t,n,a,r,c,u,m){for(var E=!1;n!==null;){if(n.tag===5){var L=n.stateNode;if(u!==null&&Hn<u.length){var W=u[Hn],et=Vh(L);(W.view||et.view)&&(E=!0);var dt;if(dt=(t.flags&4)===0)if(et.clip)dt=!0;else{dt=W.rect;var k=et.rect;dt=dt.y!==k.y||dt.x!==k.x||dt.height!==k.height||dt.width!==k.width}dt&&(t.flags|=4),et.abs?et=!W.abs:(W=W.rect,et=et.rect,et=W.height!==et.height||W.width!==et.width),et&&(t.flags|=32)}else t.flags|=32;(t.flags&4)!==0&&S_(L,Hn===0?a:a+"_"+Hn,c),E&&(t.flags&4)!==0||(Hi===null&&(Hi=[]),Hi.push(L,Hn===0?r:r+"_"+Hn,n.memoizedProps)),Hn++}else(n.tag!==22||n.memoizedState===null)&&(n.tag===30&&m?t.flags|=n.flags&32:uh(t,n.child,a,r,c,u,m)&&(E=!0));n=n.sibling}return E}function T0(t,n){for(t=t.child;t!==null;){if(t.tag===30){var a=t.memoizedProps,r=t.stateNode,c=ea(a,r),u=na(a.default,a.update),m;m=t.memoizedState,t.memoizedState=null,r=t;var E=t.child;Hn=0,c=uh(r,E,c,c,u,m,!1),(t.flags&4)!==0&&c&&bs(t,a.onUpdate)}else(t.subtreeFlags&33554432)!==0&&T0(t);t=t.sibling}}var mn=!1,Ne=!1,Vi=!1,fh=!1,b0=typeof WeakSet=="function"?WeakSet:Set,gn=null,ki=!1,Go=!1,gc=!1,hh=!1;function Ry(t,n,a){if(t=t.containerInfo,Ih=Ps,t=wm(t),Qu(t)){if("selectionStart"in t)var r={start:t.selectionStart,end:t.selectionEnd};else t:{r=(r=t.ownerDocument)&&r.defaultView||window;var c=r.getSelection&&r.getSelection();if(c&&c.rangeCount!==0){r=c.anchorNode;var u=c.anchorOffset,m=c.focusNode;c=c.focusOffset;try{r.nodeType,m.nodeType}catch{r=null;break t}var E=0,L=-1,W=-1,et=0,dt=0,k=t,$=null;e:for(;;){for(var wt;k!==r||u!==0&&k.nodeType!==3||(L=E+u),k!==m||c!==0&&k.nodeType!==3||(W=E+c),k.nodeType===3&&(E+=k.nodeValue.length),(wt=k.firstChild)!==null;)$=k,k=wt;for(;;){if(k===t)break e;if($===r&&++et===u&&(L=E),$===m&&++dt===c&&(W=E),(wt=k.nextSibling)!==null)break;k=$,$=k.parentNode}k=wt}r=L===-1||W===-1?null:{start:L,end:W}}else r=null}r=r||{start:0,end:0}}else r=null;for(Bh={focusedElem:t,selectionRange:r},Ps=!1,a=(a&335544064)===a,gn=n,n=a?9270:1024;gn!==null;){if(t=gn,a&&(r=t.deletions,r!==null))for(u=0;u<r.length;u++)a&&lh(r[u]);if(t.alternate===null&&(t.flags&2)!==0)a&&x0(t),_c(a);else{if(t.tag===22){if(r=t.alternate,t.memoizedState!==null){r!==null&&r.memoizedState===null&&a&&lh(r),_c(a);continue}else if(r!==null&&r.memoizedState!==null){a&&x0(t),_c(a);continue}}r=t.child,(t.subtreeFlags&n)!==0&&r!==null?(r.return=t,gn=r):(a&&M0(t),_c(a))}}ti=null}function _c(t){for(;gn!==null;){var n=gn,a=t,r=n.alternate,c=n.flags;switch(n.tag){case 0:case 11:case 15:break;case 1:if((c&1024)!==0&&r!==null){a=void 0,c=r.memoizedProps,r=r.memoizedState;var u=n.stateNode;try{var m=Dr(n.type,c);a=u.getSnapshotBeforeUpdate(m,r),u.__reactInternalSnapshotBeforeUpdate=a}catch(E){Pe(n,n.return,E)}}break;case 3:if((c&1024)!==0){if(r=n.stateNode.containerInfo,a=r.nodeType,a===9)qh(r);else if(a===1)switch(r.nodeName){case"HEAD":case"HTML":case"BODY":qh(r);break;default:r.textContent=""}}break;case 5:case 26:case 27:case 6:case 4:case 17:break;case 30:a&&r!==null&&(a=ea(r.memoizedProps,r.stateNode),c=n.memoizedProps,c=na(c.default,c.update),c!=="none"&&_s(r,a,c,r.memoizedState=[],!0));break;default:if((c&1024)!==0)throw Error(s(163))}if(r=n.sibling,r!==null){r.return=n.return,gn=r;break}gn=n.return}}function A0(t,n,a){var r=a.flags;switch(a.tag){case 0:case 11:case 15:Xi(t,a),r&4&&Fo(5,a);break;case 1:if(Xi(t,a),r&4)if(t=a.stateNode,n===null)try{t.componentDidMount()}catch(m){Pe(a,a.return,m)}else{var c=Dr(a.type,n.memoizedProps);n=n.memoizedState;try{t.componentDidUpdate(c,n,t.__reactInternalSnapshotBeforeUpdate)}catch(m){Pe(a,a.return,m)}}r&64&&p0(a),r&512&&Fi(a,a.return);break;case 3:if(Xi(t,a),r&64&&(t=a.updateQueue,t!==null)){if(n=null,a.child!==null)switch(a.child.tag){case 27:case 5:n=a.child.stateNode;break;case 1:n=a.child.stateNode}try{ig(t,n)}catch(m){Pe(a,a.return,m)}}break;case 27:n===null&&r&4&&v0(a);case 26:case 5:Xi(t,a),n===null&&r&4&&nh(a),r&512&&Fi(a,a.return);break;case 12:Xi(t,a);break;case 31:Xi(t,a),r&4&&D0(t,a);break;case 13:Xi(t,a),r&4&&U0(t,a),r&64&&(t=a.memoizedState,t!==null&&(t=t.dehydrated,t!==null&&(a=Fy.bind(null,a),SM(t,a))));break;case 22:if(r=a.memoizedState!==null||mn,!r){var u=n!==null&&n.memoizedState!==null||Ne;n=mn,c=Ne,mn=r,(Ne=u)&&!c?(r=2,(a.subtreeFlags&8772)!==0&&(r|=1),bi(t,a,r)):Xi(t,a),mn=n,Ne=c}break;case 30:Xi(t,a),r&512&&Fi(a,a.return);break;case 7:r&512&&Fi(a,a.return);default:Xi(t,a)}}function dh(t,n){for(t=t.child;t!==null;)R0(t,n),t=t.sibling}function R0(t,n){switch(t.tag){case 5:case 26:try{var a=t.stateNode;if(n){var r=a.style;typeof r.setProperty=="function"?r.setProperty("display","none","important"):r.display="none"}else{var c=t.stateNode,u=t.memoizedProps.style,m=u!=null&&u.hasOwnProperty("display")?u.display:null;c.style.display=m==null||typeof m=="boolean"?"":(""+m).trim()}}catch(L){Pe(t,t.return,L)}ph(t,n);break;case 6:try{t.stateNode.nodeValue=n?"":t.memoizedProps,we=!0}catch(L){Pe(t,t.return,L)}break;case 18:try{var E=t.stateNode;n?x_(E,!0):x_(t.stateNode,!1)}catch(L){Pe(t,t.return,L)}break;case 22:case 23:t.memoizedState===null&&dh(t,n);break;default:dh(t,n)}}function ph(t,n){if(t.subtreeFlags&67108864)for(t=t.child;t!==null;){t:{var a=t,r=n;switch(a.tag){case 4:R0(a,r);break t;case 22:a.memoizedState===null&&ph(a,r);break t;default:ph(a,r)}}t=t.sibling}}function C0(t){var n=t.alternate;n!==null&&(t.alternate=null,C0(n)),t.child=null,t.deletions=null,t.sibling=null,t.tag===5&&(n=t.stateNode,n!==null&&be(n)),t.stateNode=null,t.return=null,t.dependencies=null,t.memoizedProps=null,t.memoizedState=null,t.pendingProps=null,t.stateNode=null,t.updateQueue=null}var Ye=null,Gn=!1;function Ei(t,n,a){for(a=a.child;a!==null;)w0(t,n,a),a=a.sibling}function w0(t,n,a){if(Xe&&typeof Xe.onCommitFiberUnmount=="function")try{Xe.onCommitFiberUnmount(Te,a)}catch{}switch(a.tag){case 26:Ne||yn(a,n),Ei(t,n,a),a.memoizedState?a.memoizedState.count--:a.stateNode&&!Ne&&(a=a.stateNode,a.parentNode.removeChild(a));break;case 27:Ne||yn(a,n),Ho(a);var r=Ye,c=Gn;Wa(a.type)&&(Ye=a.stateNode,Gn=!1),Ei(t,n,a),L_(a.stateNode,a.type,a.memoizedProps),Ye=r,Gn=c;break;case 5:Ne||yn(a,n),Ho(a);case 6:if(a.tag===6&&Ho(a),r=Ye,c=Gn,Ye=null,Ei(t,n,a),Ye=r,Gn=c,Ye!==null)if(Gn)try{(Ye.nodeType===9?Ye.body:Ye.nodeName==="HTML"?Ye.ownerDocument.body:Ye).removeChild(a.stateNode),we=!0}catch(u){Pe(a,n,u)}else try{Ye.removeChild(a.stateNode),we=!0}catch(u){Pe(a,n,u)}break;case 18:Ye!==null&&(Gn?(t=Ye,v_(t.nodeType===9?t.body:t.nodeName==="HTML"?t.ownerDocument.body:t,a.stateNode),zs(t)):v_(Ye,a.stateNode));break;case 4:r=Ye,c=Gn,Ye=a.stateNode.containerInfo,Gn=!0,Ei(t,n,a),Ye=r,Gn=c;break;case 0:case 11:case 14:case 15:Ha(2,a,n),Ne||Ha(4,a,n),Ei(t,n,a);break;case 1:Ne||(yn(a,n),r=a.stateNode,typeof r.componentWillUnmount=="function"&&m0(a,n,r)),Ei(t,n,a);break;case 21:Ei(t,n,a);break;case 22:Ne=(r=Ne)||a.memoizedState!==null,Ei(t,n,a),Ne=r;break;case 30:yn(a,n),Ei(t,n,a);break;case 7:Ne||yn(a,n),Ei(t,n,a);break;default:Ei(t,n,a)}}function D0(t,n){if(n.memoizedState===null&&(t=n.alternate,t!==null&&(t=t.memoizedState,t!==null))){t=t.dehydrated;try{zs(t)}catch(a){Pe(n,n.return,a)}}}function U0(t,n){if(n.memoizedState===null&&(t=n.alternate,t!==null&&(t=t.memoizedState,t!==null&&(t=t.dehydrated,t!==null))))try{zs(t)}catch(a){Pe(n,n.return,a)}}function Cy(t){switch(t.tag){case 31:case 13:case 19:var n=t.stateNode;return n===null&&(n=t.stateNode=new b0),n;case 22:return t=t.stateNode,n=t._retryCache,n===null&&(n=t._retryCache=new b0),n;default:throw Error(s(435,t.tag))}}function vc(t,n){var a=Cy(t);n.forEach(function(r){if(!a.has(r)){a.add(r);var c=Hy.bind(null,t,r);r.then(c,c)}})}function Pn(t,n,a){var r=n.deletions;if(r!==null)for(var c=0;c<r.length;c++){var u=r[c],m=t,E=n,L=E;t:for(;L!==null;){switch(L.tag){case 27:if(Wa(L.type)){Ye=L.stateNode,Gn=!1;break t}break;case 5:Ye=L.stateNode,Gn=!1;break t;case 3:case 4:Ye=L.stateNode.containerInfo,Gn=!0;break t}L=L.return}if(Ye===null)throw Error(s(160));w0(m,E,u),Ye=null,Gn=!1,m=u.alternate,m!==null&&(m.return=null),u.return=null}if(n.subtreeFlags&13886)for(n=n.child;n!==null;)N0(n,t,a),n=n.sibling}var Ti=null;function N0(t,n,a){var r=t.alternate,c=t.flags;switch(t.tag){case 0:case 11:case 14:case 15:if(c&4&&(r=t.updateQueue,r=r!==null?r.events:null,r!==null))for(var u=0;u<r.length;u++){var m=r[u];m.ref.impl=m.nextImpl}Pn(n,t,a),zn(t),c&4&&(Ha(3,t,t.return),Fo(3,t),Ha(5,t,t.return));break;case 1:Pn(n,t,a),zn(t),c&512&&(Ne||r===null||yn(r,r.return)),c&64&&mn&&(t=t.updateQueue,t!==null&&(n=t.callbacks,n!==null&&(a=t.shared.hiddenCallbacks,t.shared.hiddenCallbacks=a===null?n:a.concat(n))));break;case 26:if(u=Ti,Pn(n,t,a),zn(t),c&512&&(Ne||r===null||yn(r,r.return)),c&4)if(c=r!==null?r.memoizedState:null,a=t.memoizedState,r===null)if(a===null)if(t.stateNode===null)if(mn)t.stateNode=m_(t.type,t.memoizedProps,n.containerInfo,t);else{t:{n=t.type,a=t.memoizedProps,c=u.ownerDocument||u;e:switch(n){case"title":r=c.getElementsByTagName("title")[0],(!r||r[Yt]||r[Kt]||r.namespaceURI==="http://www.w3.org/2000/svg"||r.hasAttribute("itemprop"))&&(r=c.createElement(n),c.head.insertBefore(r,c.querySelector("head > title"))),Mn(r,n,a),r[Kt]=t,oe(r),n=r;break t;case"link":if(u=F_("link","href",c).get(n+(a.href||""))){for(m=0;m<u.length;m++)if(r=u[m],r.getAttribute("href")===(a.href==null||a.href===""?null:a.href)&&r.getAttribute("rel")===(a.rel==null?null:a.rel)&&r.getAttribute("title")===(a.title==null?null:a.title)&&r.getAttribute("crossorigin")===(a.crossOrigin==null?null:a.crossOrigin)){u.splice(m,1);break e}}r=c.createElement(n),Mn(r,n,a),c.head.appendChild(r);break;case"meta":if(u=F_("meta","content",c).get(n+(a.content||""))){for(m=0;m<u.length;m++)if(r=u[m],r.getAttribute("content")===(a.content==null?null:""+a.content)&&r.getAttribute("name")===(a.name==null?null:a.name)&&r.getAttribute("property")===(a.property==null?null:a.property)&&r.getAttribute("http-equiv")===(a.httpEquiv==null?null:a.httpEquiv)&&r.getAttribute("charset")===(a.charSet==null?null:a.charSet)){u.splice(m,1);break e}}r=c.createElement(n),Mn(r,n,a),c.head.appendChild(r);break;default:throw Error(s(468,n))}r[Kt]=t,oe(r),n=r}t.stateNode=n}else mn||Jh(u,t.type,t.stateNode);else t.stateNode=B_(u,a,t.memoizedProps);else c!==a?(c===null?(n=r.stateNode,n===null||Ne||n.parentNode.removeChild(n)):c.count--,a===null?mn||Jh(u,t.type,t.stateNode):B_(u,a,t.memoizedProps)):a===null&&t.stateNode!==null&&ih(t,t.memoizedProps,r.memoizedProps);break;case 27:Pn(n,t,a),zn(t),c&512&&(Ne||r===null||yn(r,r.return)),r!==null&&c&4&&ih(t,t.memoizedProps,r.memoizedProps);break;case 5:if(u=Vi,Vi=!1,Pn(n,t,a),Vi=u,zn(t),c&512&&(Ne||r===null||yn(r,r.return)),t.flags&32){n=t.stateNode;try{$r(n,""),we=!0}catch(et){Pe(t,t.return,et)}}c&4&&t.stateNode!=null&&(n=t.memoizedProps,ih(t,n,r!==null?r.memoizedProps:n)),c&1024&&(fh=!0);break;case 6:if(Pn(n,t,a),zn(t),c&4){if(t.stateNode===null)throw Error(s(162));n=t.memoizedProps,a=t.stateNode;try{a.nodeValue=n,we=!0}catch(et){Pe(t,t.return,et)}}break;case 3:if(we=!1,Lc=null,u=Ti,Ti=Ko(n.containerInfo),Pn(n,t,a),Ti=u,zn(t),c&4&&r!==null&&r.memoizedState.isDehydrated)try{zs(n.containerInfo)}catch(et){Pe(t,t.return,et)}fh&&(fh=!1,L0(t)),we=!1;break;case 4:c=Vi,Vi=mn,r=$p(),u=Ti,Ti=Ko(t.stateNode.containerInfo),Pn(n,t,a),zn(t),Ti=u,we&&Go&&(gc=!0),we=r,Vi=c;break;case 12:Pn(n,t,a),zn(t);break;case 31:Pn(n,t,a),zn(t),c&4&&(n=t.updateQueue,n!==null&&(t.updateQueue=null,vc(t,n)));break;case 13:Pn(n,t,a),zn(t),t.child.flags&8192&&t.memoizedState!==null!=(r!==null&&r.memoizedState!==null)&&(yc=V()),c&4&&(n=t.updateQueue,n!==null&&(t.updateQueue=null,vc(t,n)));break;case 22:u=t.memoizedState!==null,m=r!==null&&r.memoizedState!==null;var E=mn,L=Ne,W=Vi;mn=E||u,Vi=W||u,Ne=L||m,Pn(n,t,a),Ne=L,Vi=W,mn=E,zn(t),c&8192&&(n=t.stateNode,n._visibility=u?n._visibility&-2:n._visibility|1,!u||r===null||m||mn||Ne||(n=m||Ne,a=mn,r=Ne,mn=u||mn,Ne=n,Ga(t,2),mn=a,Ne=r),!u&&Vi||dh(t,u)),c&4&&(n=t.updateQueue,n!==null&&(a=n.retryQueue,a!==null&&(n.retryQueue=null,vc(t,a))));break;case 19:Pn(n,t,a),zn(t),c&4&&(n=t.updateQueue,n!==null&&(t.updateQueue=null,vc(t,n)));break;case 30:c&512&&(Ne||r===null||yn(r,r.return)),c=$p(),u=Go,m=(a&335544064)===a,E=t.memoizedProps,Go=m&&na(E.default,E.update)!=="none",Pn(n,t,a),zn(t),m&&r!==null&&we&&(t.flags|=4),Go=u,we=c;break;case 21:break;case 7:c&512&&(Ne||r===null||yn(r,r.return)),r&&r.stateNode!==null&&(r.stateNode._fragmentFiber=t);default:Pn(n,t,a),zn(t)}}function zn(t){var n=t.flags;if(n&2){try{for(var a,r=t.return;r!==null;){if(_0(r)){a=r;break}r=r.return}r=null;for(var c=t.return;c!==null;){if(eh(c)){var u=c.stateNode;r===null?r=[u]:r.push(u)}if(th(c))break;c=c.return}var m=r;if(a==null)throw Error(s(160));switch(a.tag){case 27:var E=a.stateNode,L=ah(t);hc(t,L,E,m);break;case 5:var W=a.stateNode;a.flags&32&&($r(W,""),a.flags&=-33);var et=ah(t);hc(t,et,W,m);break;case 3:case 4:var dt=a.stateNode.containerInfo,k=ah(t);rh(t,k,dt,m);break;default:throw Error(s(161))}}catch($){Pe(t,t.return,$)}t.flags&=-3}n&4096&&(t.flags&=-4097)}function L0(t){if(t.subtreeFlags&1024)for(t=t.child;t!==null;){var n=t;L0(n),n.tag===5&&n.flags&1024&&(n=n.stateNode,Ps=!0,n.reset(),Ps=!1),t=t.sibling}}function vs(t,n){if(n.subtreeFlags&9270)for(n=n.child;n!==null;)O0(n,t),n=n.sibling;else T0(n)}function O0(t,n){var a=t.alternate;if(a===null)sh(t,!1);else switch(t.tag){case 3:if(hh=ki=!1,S0(),vs(n,t),!ki&&!gc){if(t=Hi,t!==null)for(var r=0;r<t.length;r+=3){a=t[r];var c=t[r+1];y_(a,t[r+2]),a=a.ownerDocument.documentElement,a!==null&&a.animate({opacity:[0,0],pointerEvents:["none","none"]},{duration:0,fill:"forwards",pseudoElement:"::view-transition-group("+c+")"})}t=n.containerInfo,t=t.nodeType===9?t.documentElement:t.ownerDocument.documentElement,t!==null&&t.style.viewTransitionName===""&&(t.style.viewTransitionName="none",t.animate({opacity:[0,0],pointerEvents:["none","none"]},{duration:0,fill:"forwards",pseudoElement:"::view-transition-group(root)"}),t.animate({width:[0,0],height:[0,0]},{duration:0,fill:"forwards",pseudoElement:"::view-transition"})),hh=!0}Hi=null;break;case 5:vs(n,t);break;case 4:r=ki,ki=!1,vs(n,t),ki&&(gc=!0),ki=r;break;case 22:t.memoizedState===null&&(a.memoizedState!==null?sh(t,!1):vs(n,t));break;case 30:r=ki,c=S0(),ki=!1,vs(n,t),ki&&(t.flags|=4);var u=t.memoizedProps,m=t.stateNode;n=ea(u,m),m=ea(a.memoizedProps,m);var E=na(u.default,u.update);E==="none"?n=!1:(u=a.memoizedState,a.memoizedState=null,a=t.child,Hn=0,n=uh(t,a,n,m,E,u,!0),Hn!==(u===null?0:u.length)&&(t.flags|=32)),(t.flags&4)!==0&&n?(bs(t,t.memoizedProps.onUpdate),Hi=c):c!==null&&(c.push.apply(c,Hi),Hi=c),ki=(t.flags&32)!==0?!0:r;break;default:vs(n,t)}}function Xi(t,n){if(n.subtreeFlags&8772)for(n=n.child;n!==null;)A0(t,n.alternate,n),n=n.sibling}function Ga(t,n){for(t=t.child;t!==null;){var a=t,r=n;switch(a.tag){case 0:case 11:case 14:case 15:Ha(4,a,a.return),Ga(a,r);break;case 1:yn(a,a.return);var c=a.stateNode;typeof c.componentWillUnmount=="function"&&m0(a,a.return,c),Ga(a,r);break;case 27:(r&2)!==0&&L_(a.stateNode,a.type,a.memoizedProps);case 5:yn(a,a.return),a.tag!==5&&a.tag!==27||Ho(a),Ga(a,r);break;case 6:Ho(a);break;case 26:yn(a,a.return),c=a.stateNode,a.memoizedState!==null||c===null||Ne||c.parentNode.removeChild(c),Ga(a,r);break;case 22:a.memoizedState===null&&Ga(a,r);break;case 30:yn(a,a.return),Ga(a,r);break;case 7:yn(a,a.return);default:Ga(a,r)}t=t.sibling}}function bi(t,n,a){for(a=(n.subtreeFlags&8772)!==0?a:a&-2,n=n.child;n!==null;){var r=n.alternate,c=t,u=n,m=u.flags,E=(a&1)!==0;switch(u.tag){case 0:case 11:case 15:bi(c,u,a),Fo(4,u);break;case 1:if(bi(c,u,a),r=u,c=r.stateNode,typeof c.componentDidMount=="function")try{c.componentDidMount()}catch(et){Pe(r,r.return,et)}if(r=u,c=r.updateQueue,c!==null){var L=r.stateNode;try{var W=c.shared.hiddenCallbacks;if(W!==null)for(c.shared.hiddenCallbacks=null,c=0;c<W.length;c++)ng(W[c],L)}catch(et){Pe(r,r.return,et)}}E&&m&64&&p0(u),Fi(u,u.return);break;case 27:(a&2)!==0&&v0(u);case 5:u.tag!==5&&u.tag!==27||g0(u),bi(c,u,a),E&&r===null&&m&4&&nh(u),Fi(u,u.return);break;case 6:g0(u);break;case 26:L=u.stateNode,u.memoizedState!==null||L===null||mn||Jh(Ko(L.ownerDocument),u.type,L),bi(c,u,a),E&&r===null&&m&4&&nh(u),Fi(u,u.return);break;case 12:bi(c,u,a);break;case 31:bi(c,u,a),E&&m&4&&D0(c,u);break;case 13:bi(c,u,a),E&&m&4&&U0(c,u);break;case 22:u.memoizedState===null&&bi(c,u,a),Fi(u,u.return);break;case 30:bi(c,u,a),Fi(u,u.return);break;case 7:Fi(u,u.return);default:bi(c,u,a)}n=n.sibling}}function mh(t,n){var a=null;t!==null&&t.memoizedState!==null&&t.memoizedState.cachePool!==null&&(a=t.memoizedState.cachePool.pool),t=null,n.memoizedState!==null&&n.memoizedState.cachePool!==null&&(t=n.memoizedState.cachePool.pool),t!==a&&(t!=null&&t.refCount++,a!=null&&Ao(a))}function gh(t,n){t=null,n.alternate!==null&&(t=n.alternate.memoizedState.cache),n=n.memoizedState.cache,n!==t&&(n.refCount++,t!=null&&Ao(t))}function mi(t,n,a,r){var c=(a&335544064)===a;if(n.subtreeFlags&(c?10262:10256))for(n=n.child;n!==null;)P0(t,n,a,r),n=n.sibling;else c&&E0(n)}function P0(t,n,a,r){var c=(a&335544064)===a;c&&n.alternate===null&&n.return!==null&&n.return.alternate!==null&&mc(n);var u=n.flags;switch(n.tag){case 0:case 11:case 15:mi(t,n,a,r),u&2048&&Fo(9,n);break;case 1:mi(t,n,a,r);break;case 3:mi(t,n,a,r),c&&hh&&(t=t.containerInfo,t=t.nodeType===9?t.body:t.nodeName==="HTML"?t.ownerDocument.body:t,t.style.viewTransitionName==="root"&&(t.style.viewTransitionName=""),t=t.ownerDocument.documentElement,t!==null&&t.style.viewTransitionName==="none"&&(t.style.viewTransitionName="")),u&2048&&(u=null,n.alternate!==null&&(u=n.alternate.memoizedState.cache),n=n.memoizedState.cache,n!==u&&(n.refCount++,u!=null&&Ao(u)));break;case 12:if(u&2048){mi(t,n,a,r),u=n.stateNode;try{var m=n.memoizedProps,E=m.id,L=m.onPostCommit;typeof L=="function"&&L(E,n.alternate===null?"mount":"update",u.passiveEffectDuration,-0)}catch(W){Pe(n,n.return,W)}}else mi(t,n,a,r);break;case 31:mi(t,n,a,r);break;case 13:mi(t,n,a,r);break;case 23:break;case 22:m=n.stateNode,E=n.alternate,n.memoizedState!==null?(c&&E!==null&&E.memoizedState===null&&mc(E),m._visibility&2?mi(t,n,a,r):Vo(t,n)):(c&&E!==null&&E.memoizedState!==null&&mc(n),m._visibility&2?mi(t,n,a,r):(m._visibility|=2,xs(t,n,a,r,(n.subtreeFlags&10256)!==0||!1))),u&2048&&mh(E,n);break;case 24:mi(t,n,a,r),u&2048&&gh(n.alternate,n);break;case 30:c&&(u=n.alternate,u!==null&&(Gi(u.child,!0),Gi(n.child,!0))),mi(t,n,a,r);break;default:mi(t,n,a,r)}}function xs(t,n,a,r,c){for(c=c&&((n.subtreeFlags&10256)!==0||!1),n=n.child;n!==null;){var u=t,m=n,E=a,L=r,W=m.flags;switch(m.tag){case 0:case 11:case 15:xs(u,m,E,L,c),Fo(8,m);break;case 23:break;case 22:var et=m.stateNode;m.memoizedState!==null?et._visibility&2?xs(u,m,E,L,c):Vo(u,m):(et._visibility|=2,xs(u,m,E,L,c)),c&&W&2048&&mh(m.alternate,m);break;case 24:xs(u,m,E,L,c),c&&W&2048&&gh(m.alternate,m);break;default:xs(u,m,E,L,c)}n=n.sibling}}function Vo(t,n){if(n.subtreeFlags&10256)for(n=n.child;n!==null;){var a=t,r=n,c=r.flags;switch(r.tag){case 22:Vo(a,r),c&2048&&mh(r.alternate,r);break;case 24:Vo(a,r),c&2048&&gh(r.alternate,r);break;default:Vo(a,r)}n=n.sibling}}var Ur=8192;function Nr(t,n,a){if(t.subtreeFlags&Ur)for(t=t.child;t!==null;)z0(t,n,a),t=t.sibling}function z0(t,n,a){switch(t.tag){case 26:Nr(t,n,a),t.flags&Ur&&(t.memoizedState!==null?OM(a,Ti,t.memoizedState,t.memoizedProps):(t=t.stateNode,(n&335544128)===n&&k_(a,t)));break;case 5:Nr(t,n,a),t.flags&Ur&&(t=t.stateNode,(n&335544128)===n&&k_(a,t));break;case 3:case 4:var r=Ti;Ti=Ko(t.stateNode.containerInfo),Nr(t,n,a),Ti=r;break;case 22:t.memoizedState===null&&(r=t.alternate,r!==null&&r.memoizedState!==null?(r=Ur,Ur=16777216,Nr(t,n,a),Ur=r):Nr(t,n,a));break;case 30:if((t.flags&Ur)!==0&&(r=t.memoizedProps.name,r!=null&&r!=="auto")){var c=t.stateNode;c.paired=null,ti===null&&(ti=new Map),ti.set(r,c)}Nr(t,n,a);break;default:Nr(t,n,a)}}function I0(t){var n=t.alternate;if(n!==null&&(t=n.child,t!==null)){n.child=null;do n=t.sibling,t.sibling=null,t=n;while(t!==null)}}function ko(t){var n=t.deletions;if((t.flags&16)!==0){if(n!==null)for(var a=0;a<n.length;a++){var r=n[a];gn=r,F0(r,t)}I0(t)}if(t.subtreeFlags&10256)for(t=t.child;t!==null;)B0(t),t=t.sibling}function B0(t){switch(t.tag){case 0:case 11:case 15:ko(t),t.flags&2048&&Ha(9,t,t.return);break;case 3:ko(t);break;case 12:ko(t);break;case 22:var n=t.stateNode;t.memoizedState!==null&&n._visibility&2&&(t.return===null||t.return.tag!==13)?(n._visibility&=-3,xc(t)):ko(t);break;default:ko(t)}}function xc(t){var n=t.deletions;if((t.flags&16)!==0){if(n!==null)for(var a=0;a<n.length;a++){var r=n[a];gn=r,F0(r,t)}I0(t)}for(t=t.child;t!==null;){switch(n=t,n.tag){case 0:case 11:case 15:Ha(8,n,n.return),xc(n);break;case 22:a=n.stateNode,a._visibility&2&&(a._visibility&=-3,xc(n));break;default:xc(n)}t=t.sibling}}function F0(t,n){for(;gn!==null;){var a=gn;switch(a.tag){case 0:case 11:case 15:Ha(8,a,n);break;case 23:case 22:if(a.memoizedState!==null&&a.memoizedState.cachePool!==null){var r=a.memoizedState.cachePool.pool;r!=null&&r.refCount++}break;case 24:Ao(a.memoizedState.cache)}if(r=a.child,r!==null)r.return=a,gn=r;else t:for(a=t;gn!==null;){r=gn;var c=r.sibling,u=r.return;if(C0(r),r===a){gn=null;break t}if(c!==null){c.return=u,gn=c;break t}gn=u}}}var wy={getCacheForType:function(t){var n=vn(en),a=n.data.get(t);return a===void 0&&(a=t(),n.data.set(t,a)),a},cacheSignal:function(){return vn(en).controller.signal}},Dy=typeof WeakMap=="function"?WeakMap:Map,De=0,Ge=null,xe=null,ye=0,Oe=0,ei=null,Va=!1,Ss=!1,_h=!1,fa=0,Qe=0,ka=0,Lr=0,Sc=0,ni=0,ys=0,Xo=null,Vn=null,vh=!1,yc=0,H0=0,Mc=1/0,Ec=null,Xa=null,je=0,Ai=null,Or=null,qi=0,xh=0,Sh=null,G0=null,Ms=null,Es=null,Ts=null,qo=0,Tc=null;function ii(){return(De&2)!==0&&ye!==0?ye&-ye:Et.T!==null?Dh():Wt()}function V0(){if(ni===0)if((ye&536870912)===0||ge){var t=mr;mr<<=1,(mr&3932160)===0&&(mr=262144),ni=t}else ni=536870912;return t=xn.current,t!==null&&(t.flags|=32),ni}function bs(t,n){if(n!=null){var a=t.stateNode,r=a.ref;r===null&&(r=a.ref=M_(ea(t.memoizedProps,a))),Es===null&&(Es=[]),Es.push(n.bind(null,r))}}function kn(t,n,a){(t===Ge&&(Oe===2||Oe===9)||t.cancelPendingCommit!==null)&&(As(t,0),qa(t,ye,ni,!1)),R(t,a),((De&2)===0||t!==Ge)&&(t===Ge&&((De&2)===0&&(Lr|=a),Qe===4&&qa(t,ye,ni,!1)),Yi(t))}function k0(t,n,a){if((De&6)!==0)throw Error(s(327));var r=!a&&(n&127)===0&&(n&t.expiredLanes)===0||ba(t,n),c=r?Ly(t,n):Mh(t,n,!0),u=r;do{if(c===0){Ss&&!r&&qa(t,n,0,!1);break}else{if(a=t.current.alternate,u&&!Uy(a)){c=Mh(t,n,!1),u=!1;continue}if(c===2){if(u=n,t.errorRecoveryDisabledLanes&u)var m=0;else m=t.pendingLanes&-536870913,m=m!==0?m:m&536870912?536870912:0;if(m!==0){n=m;t:{var E=t;c=Xo;var L=E.current.memoizedState.isDehydrated;if(L&&(As(E,m).flags|=256),m=Mh(E,m,!1),m!==2&&m!==6){if(_h&&!L){E.errorRecoveryDisabledLanes|=u,Lr|=u,c=4;break t}u=Vn,Vn=c,u!==null&&(Vn===null?Vn=u:Vn.push.apply(Vn,u))}c=m}if(u=!1,c!==2)continue}}if(c===1){As(t,0),qa(t,n,0,!0);break}t:{switch(r=t,u=c,u){case 0:case 1:throw Error(s(345));case 4:if((n&4194048)!==n&&(n&62914560)!==n)break;case 6:qa(r,n,ni,!Va);break t;case 2:Vn=null;break;case 3:case 5:break;default:throw Error(s(329))}if((n&62914560)===n&&(c=yc+300-V(),10<c)){if(qa(r,n,ni,!Va),Ji(r,0,!0)!==0)break t;qi=n,r.timeoutHandle=Gh(X0.bind(null,r,a,Vn,Ec,vh,n,ni,Lr,ys,Va,u,"Throttled",-0,0),c);break t}X0(r,a,Vn,Ec,vh,n,ni,Lr,ys,Va,u,null,-0,0)}}break}while(!0);Yi(t)}function X0(t,n,a,r,c,u,m,E,L,W,et,dt,k,$){t.timeoutHandle=-1;var wt=n.subtreeFlags,qt=(u&335544064)===u;if(dt=null,(qt||wt&8192||(wt&16785408)===16785408)&&(dt={stylesheets:null,count:0,imgCount:0,imgBytes:0,suspenseyImages:[],waitingForImages:!0,waitingForViewTransition:!1,unsuspend:zi},ti=null,z0(n,u,dt),qt&&(wt=dt,qt=t.containerInfo,qt=(qt.nodeType===9?qt:qt.ownerDocument).__reactViewTransition,qt!=null&&(wt.count++,wt.waitingForViewTransition=!0,wt=$o.bind(wt),qt.finished.then(wt,wt))),wt=(u&62914560)===u?yc-V():(u&4194048)===u?H0-V():0,wt=PM(dt,wt),wt!==null)){qi=u,t.cancelPendingCommit=wt(J0.bind(null,t,n,u,a,r,c,m,E,L,W,et,dt,null,k,$)),qa(t,u,m,!W);return}J0(t,n,u,a,r,c,m,E,L,W,et,dt)}function Uy(t){for(var n=t;;){var a=n.tag;if((a===0||a===11||a===15)&&n.flags&16384&&(a=n.updateQueue,a!==null&&(a=a.stores,a!==null)))for(var r=0;r<a.length;r++){var c=a[r],u=c.getSnapshot;c=c.value;try{if(!Jn(u(),c))return!1}catch{return!1}}if(a=n.child,n.subtreeFlags&16384&&a!==null)a.return=n,n=a;else{if(n===t)break;for(;n.sibling===null;){if(n.return===null||n.return===t)return!0;n=n.return}n.sibling.return=n.return,n=n.sibling}}return!0}function qa(t,n,a,r){n=ho(t,n),n&=~Sc,n&=~Lr,t.suspendedLanes|=n,t.pingedLanes&=~n,r&&(t.warmLanes|=n),r=t.expirationTimes;for(var c=n;0<c;){var u=31-bn(c),m=1<<u;r[u]=-1,c&=~m}a!==0&&ot(t,a,n)}function bc(){return(De&6)===0?(Yo(0),!1):!0}function yh(){if(xe!==null){if(Oe===0)var t=xe.return;else t=xe,ra=yr=null,wf(t),hs=null,wo=0,t=xe;for(;t!==null;)d0(t.alternate,t),t=t.return;xe=null}}function As(t,n){var a=t.timeoutHandle;return a!==-1&&(t.timeoutHandle=-1,eM(a)),a=t.cancelPendingCommit,a!==null&&(t.cancelPendingCommit=null,a()),qi=0,yh(),Ge=t,xe=a=ia(t.current,null),ye=n,Oe=0,ei=null,Va=!1,Ss=ba(t,n),_h=!1,ys=ni=Sc=Lr=ka=Qe=0,Vn=Xo=null,vh=!1,fa=ho(t,n),Ll(),a}function q0(t,n){ce=null,Et.H=ac,n===fs||n===Xl?(n=Jm(),Oe=3):n===gf?(n=Jm(),Oe=4):Oe=n===Xf?8:n!==null&&typeof n=="object"&&typeof n.then=="function"?6:1,ei=n,xe===null&&(Qe=1,rc(t,fi(n,t.current)))}function Y0(){var t=xn.current;return t===null?!0:(ye&4194048)===ye?Cn===null:(ye&62914560)===ye||(ye&536870912)!==0?t===Cn:!1}function W0(){var t=Et.H;return Et.H=ac,t===null?ac:t}function j0(){var t=Et.A;return Et.A=wy,t}function Ac(){Qe=4,Va||(ye&4194048)!==ye&&xn.current!==null||(Ss=!0),(ka&134217727)===0&&(Lr&134217727)===0||Ge===null||qa(Ge,ye,ni,!1)}function Mh(t,n,a){var r=De;De|=2;var c=W0(),u=j0();(Ge!==t||ye!==n)&&(Ec=null,As(t,n)),n=!1;var m=Qe;t:do try{if(Oe!==0&&xe!==null){var E=xe,L=ei;switch(Oe){case 8:yh(),m=6;break t;case 3:case 2:case 9:case 6:xn.current===null&&(n=!0);var W=Oe;if(Oe=0,ei=null,Rs(t,E,L,W),a&&Ss){m=0;break t}break;default:W=Oe,Oe=0,ei=null,Rs(t,E,L,W)}}Ny(),m=Qe;break}catch(et){q0(t,et)}while(!0);return n&&t.shellSuspendCounter++,ra=yr=null,De=r,Et.H=c,Et.A=u,xe===null&&(Ge=null,ye=0,Ll()),m}function Ny(){for(;xe!==null;)Z0(xe)}function Ly(t,n){var a=De;De|=2;var r=W0(),c=j0();Ge!==t||ye!==n?(Ec=null,Mc=V()+500,As(t,n)):Ss=ba(t,n);t:do try{if(Oe!==0&&xe!==null){n=xe;var u=ei;e:switch(Oe){case 1:Oe=0,ei=null,Rs(t,n,u,1);break;case 2:case 9:if(Km(u)){Oe=0,ei=null,K0(n);break}n=function(){Oe!==2&&Oe!==9||Ge!==t||(Oe=7),Yi(t)},u.then(n,n);break t;case 3:Oe=7;break t;case 4:Oe=5;break t;case 7:Km(u)?(Oe=0,ei=null,K0(n)):(Oe=0,ei=null,Rs(t,n,u,7));break;case 5:var m=null;switch(xe.tag){case 26:m=xe.memoizedState;case 5:case 27:var E=xe;if(m?G_(m):E.stateNode.complete){Oe=0,ei=null;var L=E.sibling;if(L!==null)xe=L;else{var W=E.return;W!==null?(xe=W,Rc(W)):xe=null}break e}}Oe=0,ei=null,Rs(t,n,u,5);break;case 6:Oe=0,ei=null,Rs(t,n,u,6);break;case 8:yh(),Qe=6;break t;default:throw Error(s(462))}}Oy();break}catch(et){q0(t,et)}while(!0);return ra=yr=null,Et.H=r,Et.A=c,De=a,xe!==null?0:(Ge=null,ye=0,Ll(),Qe)}function Oy(){for(;xe!==null&&!le();)Z0(xe)}function Z0(t){var n=f0(t.alternate,t,fa);t.memoizedProps=t.pendingProps,n===null?Rc(t):xe=n}function K0(t){var n=t,a=n.alternate;switch(n.tag){case 15:case 0:n=a0(a,n,n.pendingProps,n.type,void 0,ye);break;case 11:n=a0(a,n,n.pendingProps,n.type.render,n.ref,ye);break;case 5:wf(n);var r=n;r===pn&&(ge?(Fl(r),r.tag===5&&r.stateNode!=null&&(Ve=r.stateNode)):(Fl(r),ge=!0));default:d0(a,n),n=xe=Fm(n,fa),n=f0(a,n,fa)}t.memoizedProps=t.pendingProps,n===null?Rc(t):xe=n}function Rs(t,n,a,r){ra=yr=null,wf(n),hs=null,wo=0;var c=n.return;try{if(yy(t,c,n,a,ye)){Qe=1,rc(t,fi(a,t.current)),xe=null;return}}catch(u){if(c!==null)throw xe=c,u;Qe=1,rc(t,fi(a,t.current)),xe=null;return}n.flags&32768?(ge||r===1?t=!0:Ss||(ye&536870912)!==0?t=!1:(Va=t=!0,(r===2||r===9||r===3||r===6)&&(r=xn.current,r!==null&&r.tag===13&&(r.flags|=16384))),Q0(n,t)):Rc(n)}function Rc(t){var n=t;do{if((n.flags&32768)!==0){Q0(n,Va);return}t=n.return;var a=by(n.alternate,n,fa);if(a!==null){xe=a;return}if(n=n.sibling,n!==null){xe=n;return}xe=n=t}while(n!==null);Qe===0&&(Qe=5)}function Q0(t,n){do{var a=Ay(t.alternate,t);if(a!==null){a.flags&=32767,xe=a;return}if(a=t.return,a!==null&&(a.flags|=32768,a.subtreeFlags=0,a.deletions=null),!n&&(t=t.sibling,t!==null)){xe=t;return}xe=t=a}while(t!==null);Qe=6,xe=null}function J0(t,n,a,r,c,u,m,E,L,W,et,dt){t.cancelPendingCommit=null;do Cc();while(je!==0);if((De&6)!==0)throw Error(s(327));if(n!==null){if(n===t.current)throw Error(s(177));t===Ge&&(xe=Ge=null,ye=0),Or=n,Ai=t,qi=a,Sh=c,G0=r,Py(t,n,a,m,E,L,dt)}}function Py(t,n,a,r,c,u,m){var E=n.lanes|n.childLanes;if(xh=E,E|=nf,Z(t,a,E,r,c,u),Es=null,(a&335544064)===a?(Ts=cy(t),r=10262):(Ts=null,r=10256),(n.subtreeFlags&r)!==0||(n.flags&r)!==0?(t.callbackNode=null,t.callbackPriority=0,Gy(Pt,function(){return Ah(),null})):(t.callbackNode=null,t.callbackPriority=0),dc=!1,r=(n.flags&13878)!==0,(n.subtreeFlags&13878)!==0||r){r=Et.T,Et.T=null,c=At.p,At.p=2,u=De,De|=4;try{Ry(t,n,a)}finally{De=u,At.p=c,Et.T=r}}je=1,dc?Ms=oM(m,t.containerInfo,Ts,Eh,Th,Iy,bh,Ah,zy):(Eh(),Th(),bh())}function zy(t){if(je!==0){var n=Ai.onRecoverableError;n(t,{componentStack:null})}}function Iy(){je===3&&(je=0,O0(Or,Ai),je=4)}function Eh(){if(je===1){je=0;var t=Ai,n=Or,a=qi,r=(n.flags&13878)!==0;if((n.subtreeFlags&13878)!==0||r){r=Et.T,Et.T=null;var c=At.p;At.p=2;var u=De;De|=4;try{Go=gc=!1,N0(n,t,a),a=Bh;var m=wm(t.containerInfo),E=a.focusedElem,L=a.selectionRange;if(m!==E&&E&&E.ownerDocument&&Cm(E.ownerDocument.documentElement,E)){if(L!==null&&Qu(E)){var W=L.start,et=L.end;if(et===void 0&&(et=W),"selectionStart"in E)E.selectionStart=W,E.selectionEnd=Math.min(et,E.value.length);else{var dt=E.ownerDocument||document,k=dt&&dt.defaultView||window;if(k.getSelection){var $=k.getSelection(),wt=E.textContent.length,qt=Math.min(L.start,wt),ue=L.end===void 0?qt:Math.min(L.end,wt);!$.extend&&qt>ue&&(m=ue,ue=qt,qt=m);var Y=Rm(E,qt),I=Rm(E,ue);if(Y&&I&&($.rangeCount!==1||$.anchorNode!==Y.node||$.anchorOffset!==Y.offset||$.focusNode!==I.node||$.focusOffset!==I.offset)){var Q=dt.createRange();Q.setStart(Y.node,Y.offset),$.removeAllRanges(),qt>ue?($.addRange(Q),$.extend(I.node,I.offset)):(Q.setEnd(I.node,I.offset),$.addRange(Q))}}}}for(dt=[],$=E;$=$.parentNode;)$.nodeType===1&&dt.push({element:$,left:$.scrollLeft,top:$.scrollTop});for(typeof E.focus=="function"&&E.focus(),E=0;E<dt.length;E++){var ht=dt[E];ht.element.scrollLeft=ht.left,ht.element.scrollTop=ht.top}}Ps=!!Ih,Bh=Ih=null}finally{De=u,At.p=c,Et.T=r}}t.current=n,je=2}}function Th(){if(je===2){je=0;var t=Ai,n=Or,a=(n.flags&8772)!==0;if((n.subtreeFlags&8772)!==0||a){a=Et.T,Et.T=null;var r=At.p;At.p=2;var c=De;De|=4;try{A0(t,n.alternate,n)}finally{De=c,At.p=r,Et.T=a}}je=3}}function bh(){if(je===4||je===3){je=0;var t=Ms;Ms=null,Ie();var n=Ai,a=Or,r=qi,c=G0,u=(r&335544064)===r?10262:10256;if((a.subtreeFlags&u)!==0||(a.flags&u)!==0?je=5:(je=0,Or=Ai=null,$0(n,n.pendingLanes)),u=n.pendingLanes,u===0&&(Xa=null),zt(r),a=a.stateNode,Xe&&typeof Xe.onCommitFiberRoot=="function")try{Xe.onCommitFiberRoot(Te,a,void 0,(a.current.flags&128)===128)}catch{}if(c!==null){a=Et.T,u=At.p,At.p=2,Et.T=null;try{for(var m=n.onRecoverableError,E=0;E<c.length;E++){var L=c[E];m(L.value,{componentStack:L.stack})}}finally{Et.T=a,At.p=u}}if(c=Es,m=Ts,Ts=null,c!==null&&(Es=null,m===null&&(m=[]),t!==null))for(L=0;L<c.length;L++)a=(0,c[L])(m),a!==void 0&&t.finished.finally(a);(qi&3)!==0&&Cc(),Yi(n),u=n.pendingLanes,(r&261930)!==0&&(u&42)!==0?n===Tc?qo++:(qo=0,Tc=n):(qo=0,Tc=null),Yo(0)}}function $0(t,n){(t.pooledCacheLanes&=n)===0&&(n=t.pooledCache,n!=null&&(t.pooledCache=null,Ao(n)))}function Cc(){return Ms!==null&&(Ms.skipTransition(),Ms=null),Eh(),Th(),bh(),Ah()}function Ah(){if(je!==5)return!1;var t=Ai,n=xh;xh=0;var a=zt(qi),r=Et.T,c=At.p;try{At.p=32>a?32:a,Et.T=null,a=Sh,Sh=null;var u=Ai,m=qi;if(je=0,Or=Ai=null,qi=0,(De&6)!==0)throw Error(s(331));var E=De;if(De|=4,B0(u.current),P0(u,u.current,m,a),De=E,Yo(0,!1),Xe&&typeof Xe.onPostCommitFiberRoot=="function")try{Xe.onPostCommitFiberRoot(Te,u)}catch{}return!0}finally{At.p=c,Et.T=r,$0(t,n)}}function t_(t,n,a){n=fi(a,n),n=kf(t.stateNode,n,2),t=za(t,n,2),t!==null&&(R(t,2),Yi(t))}function Pe(t,n,a){if(t.tag===3)t_(t,t,a);else for(;n!==null;){if(n.tag===3){t_(n,t,a);break}else if(n.tag===1){var r=n.stateNode;if(typeof n.type.getDerivedStateFromError=="function"||typeof r.componentDidCatch=="function"&&(Xa===null||!Xa.has(r))){t=fi(a,t),a=Kg(2),r=za(n,a,2),r!==null&&(Qg(a,r,n,t),R(r,2),Yi(r));break}}n=n.return}}function Rh(t,n,a){var r=t.pingCache;if(r===null){r=t.pingCache=new Dy;var c=new Set;r.set(n,c)}else c=r.get(n),c===void 0&&(c=new Set,r.set(n,c));c.has(a)||(_h=!0,c.add(a),t=By.bind(null,t,n,a),n.then(t,t))}function By(t,n,a){var r=t.pingCache;r!==null&&r.delete(n),t.pingedLanes|=t.suspendedLanes&a,t.warmLanes&=~a,Ge===t&&(ye&a)===a&&((Qe===4||Qe===3&&(ye&62914560)===ye&&300>V()-yc)&&(De&2)===0?As(t,0):Sc|=a,ys===ye&&(ys=0)),Yi(t)}function e_(t,n){n===0&&(n=yl()),t=vr(t,n),t!==null&&(R(t,n),Yi(t))}function Fy(t){var n=t.memoizedState,a=0;n!==null&&(a=n.retryLane),e_(t,a)}function Hy(t,n){var a=0;switch(t.tag){case 31:case 13:var r=t.stateNode,c=t.memoizedState;c!==null&&(a=c.retryLane);break;case 19:r=t.stateNode;break;case 22:r=t.stateNode._retryCache;break;default:throw Error(s(314))}r!==null&&r.delete(n),e_(t,a)}function Gy(t,n){return kt(t,n)}var Cs=null,ws=null,Ch=!1,wc=!1,wh=!1,Ya=0;function Yi(t){t!==ws&&t.next===null&&(ws===null?Cs=ws=t:ws=ws.next=t),wc=!0,Ch||(Ch=!0,ky())}function Yo(t,n){if(!wh&&wc){wh=!0;do for(var a=!1,r=Cs;r!==null;){if(t!==0){var c=r.pendingLanes;if(c===0)var u=0;else{var m=r.suspendedLanes,E=r.pingedLanes;u=(1<<31-bn(42|t)+1)-1,u&=c&~(m&~E),u=u&201326741?u&201326741|1:u?u|2:0}u!==0&&(a=!0,r_(r,u))}else u=ye,u=Ji(r,r===Ge?u:0,r.cancelPendingCommit!==null||r.timeoutHandle!==-1),(u&3)===0||ba(r,u)||(a=!0,r_(r,u));r=r.next}while(a);wh=!1}}function Vy(){n_()}function n_(){wc=Ch=!1;var t=0;Ya!==0&&tM()&&(t=Ya);for(var n=V(),a=null,r=Cs;r!==null;){var c=r.next,u=i_(r,n);u===0?(r.next=null,a===null?Cs=c:a.next=c,c===null&&(ws=a)):(a=r,(t!==0||(u&3)!==0)&&(wc=!0)),r=c}je!==0&&je!==5||Yo(t),Ya!==0&&(Ya=0)}function i_(t,n){for(var a=t.suspendedLanes,r=t.pingedLanes,c=t.expirationTimes,u=t.pendingLanes&-62914561;0<u;){var m=31-bn(u),E=1<<m,L=c[m];L===-1?((E&a)===0||(E&r)!==0)&&(c[m]=Lu(E,n)):L<=n&&(t.expiredLanes|=E),u&=~E}if(n=Ge,a=ye,a=Ji(t,t===n?a:0,t.cancelPendingCommit!==null||t.timeoutHandle!==-1),r=t.callbackNode,a===0||t===n&&(Oe===2||Oe===9)||t.cancelPendingCommit!==null)return r!==null&&r!==null&&_e(r),t.callbackNode=null,t.callbackPriority=0;if((a&3)===0||ba(t,a)){if(n=a&-a,n===t.callbackPriority)return n;switch(r!==null&&_e(r),zt(a)){case 2:case 8:a=vt;break;case 32:a=Pt;break;case 268435456:a=se;break;default:a=Pt}return r=a_.bind(null,t),a=kt(a,r),t.callbackPriority=n,t.callbackNode=a,n}return r!==null&&r!==null&&_e(r),t.callbackPriority=2,t.callbackNode=null,2}function a_(t,n){if(je!==0&&je!==5)return t.callbackNode=null,t.callbackPriority=0,null;var a=t.callbackNode;if(Cc()&&t.callbackNode!==a)return null;var r=ye;return r=Ji(t,t===Ge?r:0,t.cancelPendingCommit!==null||t.timeoutHandle!==-1),r===0?null:(k0(t,r,n),i_(t,V()),t.callbackNode!=null&&t.callbackNode===a?a_.bind(null,t):null)}function r_(t,n){if(Cc())return null;k0(t,n,!0)}function ky(){nM(function(){(De&6)!==0?kt(ft,Vy):n_()})}function Dh(){if(Ya===0){var t=Tr;t===0&&(t=pr,pr<<=1,(pr&261888)===0&&(pr=256)),Ya=t}return Ya}function s_(t){return t==null||typeof t=="symbol"||typeof t=="boolean"?null:typeof t=="function"?t:bl(t)}function Xy(t,n,a,r,c){if(n==="submit"&&a&&a.stateNode===c){var u=s_((c[Bt]||null).action),m=r.submitter;m&&(n=(n=m[Bt]||null)?s_(n.formAction):m.getAttribute("formAction"),n!==null&&(u=n,m=null));var E=new wl("action","action",null,r,c);t.push({event:E,listeners:[{instance:null,listener:function(){if(r.defaultPrevented){if(Ya!==0){var L=new FormData(c,m);Bf(a,{pending:!0,data:L,method:c.method,action:u},null,L)}}else typeof u=="function"&&(E.preventDefault(),L=new FormData(c,m),Bf(a,{pending:!0,data:L,method:c.method,action:u},u,L))},currentTarget:c}]})}}for(var Uh=0;Uh<ef.length;Uh++){var Nh=ef[Uh],qy=Nh.toLowerCase(),Yy=Nh[0].toUpperCase()+Nh.slice(1);Mi(qy,"on"+Yy)}Mi(Nm,"onAnimationEnd"),Mi(Lm,"onAnimationIteration"),Mi(Om,"onAnimationStart"),Mi("dblclick","onDoubleClick"),Mi("focusin","onFocus"),Mi("focusout","onBlur"),Mi(ey,"onTransitionRun"),Mi(ny,"onTransitionStart"),Mi(iy,"onTransitionCancel"),Mi(Pm,"onTransitionEnd"),Nn("onMouseEnter",["mouseout","mouseover"]),Nn("onMouseLeave",["mouseout","mouseover"]),Nn("onPointerEnter",["pointerout","pointerover"]),Nn("onPointerLeave",["pointerout","pointerover"]),Rn("onChange","change click focusin focusout input keydown keyup selectionchange".split(" ")),Rn("onSelect","focusout contextmenu dragend focusin keydown keyup mousedown mouseup selectionchange".split(" ")),Rn("onBeforeInput",["compositionend","keypress","textInput","paste"]),Rn("onCompositionEnd","compositionend focusout keydown keypress keyup mousedown".split(" ")),Rn("onCompositionStart","compositionstart focusout keydown keypress keyup mousedown".split(" ")),Rn("onCompositionUpdate","compositionupdate focusout keydown keypress keyup mousedown".split(" "));var Wo="abort canplay canplaythrough durationchange emptied encrypted ended error loadeddata loadedmetadata loadstart pause play playing progress ratechange resize seeked seeking stalled suspend timeupdate volumechange waiting".split(" "),Wy=new Set("beforetoggle cancel close invalid load scroll scrollend toggle".split(" ").concat(Wo));function o_(t,n){n=(n&4)!==0;for(var a=0;a<t.length;a++){var r=t[a],c=r.event;r=r.listeners;t:{var u=void 0;if(n)for(var m=r.length-1;0<=m;m--){var E=r[m],L=E.instance,W=E.currentTarget;if(E=E.listener,L!==u&&c.isPropagationStopped())break t;u=E,c.currentTarget=W;try{u(c)}catch(et){Nl(et)}c.currentTarget=null,u=L}else for(m=0;m<r.length;m++){if(E=r[m],L=E.instance,W=E.currentTarget,E=E.listener,L!==u&&c.isPropagationStopped())break t;u=E,c.currentTarget=W;try{u(c)}catch(et){Nl(et)}c.currentTarget=null,u=L}}}}function Se(t,n){var a=n[Le];a===void 0&&(a=n[Le]=new Set);var r=t+"__bubble";a.has(r)||(l_(n,t,2,!1),a.add(r))}function Lh(t,n,a){var r=0;n&&(r|=4),l_(a,t,r,n)}var Dc="_reactListening"+Math.random().toString(36).slice(2);function Oh(t){if(!t[Dc]){t[Dc]=!0,Aa.forEach(function(a){a!=="selectionchange"&&(Wy.has(a)||Lh(a,!1,t),Lh(a,!0,t))});var n=t.nodeType===9?t:t.ownerDocument;n===null||n[Dc]||(n[Dc]=!0,Lh("selectionchange",!1,n))}}function l_(t,n,a,r){switch(Q_(n)){case 2:var c=FM;break;case 8:c=HM;break;default:c=td}a=c.bind(null,n,a,t),c=void 0,!Gu||n!=="touchstart"&&n!=="touchmove"&&n!=="wheel"||(c=!0),r?c!==void 0?t.addEventListener(n,a,{capture:!0,passive:c}):t.addEventListener(n,a,!0):c!==void 0?t.addEventListener(n,a,{passive:c}):t.addEventListener(n,a,!1)}function Ph(t,n,a,r,c){var u=r;if((n&1)===0&&(n&2)===0&&r!==null)t:for(;;){if(r===null)return;var m=r.tag;if(m===3||m===4){var E=r.stateNode.containerInfo;if(E===c)break;if(m===4)for(m=r.return;m!==null;){var L=m.tag;if((L===3||L===4)&&m.stateNode.containerInfo===c)return;m=m.return}for(;E!==null;){if(m=on(E),m===null)return;if(L=m.tag,L===5||L===6||L===26||L===27){r=u=m;continue t}E=E.parentNode}}r=r.return}lm(function(){var W=u,et=Fu(a),dt=[];t:{var k=zm.get(t);if(k!==void 0){var $=wl,wt=t;switch(t){case"keypress":if(Rl(a)===0)break t;case"keydown":case"keyup":$=US;break;case"focusin":wt="focus",$=qu;break;case"focusout":wt="blur",$=qu;break;case"beforeblur":case"afterblur":$=qu;break;case"click":if(a.button===2)break t;case"auxclick":case"dblclick":case"mousedown":case"mousemove":case"mouseup":case"mouseout":case"mouseover":case"contextmenu":$=fm;break;case"drag":case"dragend":case"dragenter":case"dragexit":case"dragleave":case"dragover":case"dragstart":case"drop":$=xS;break;case"touchcancel":case"touchend":case"touchmove":case"touchstart":$=zS;break;case Nm:case Lm:case Om:$=MS;break;case Pm:$=BS;break;case"scroll":case"scrollend":$=_S;break;case"wheel":$=HS;break;case"copy":case"cut":case"paste":$=TS;break;case"gotpointercapture":case"lostpointercapture":case"pointercancel":case"pointerdown":case"pointermove":case"pointerout":case"pointerover":case"pointerup":$=dm;break;case"submit":$=OS;break;case"toggle":case"beforetoggle":$=VS}var qt=(n&4)!==0,ue=!qt&&(t==="scroll"||t==="scrollend"),Y=qt?k!==null?k+"Capture":null:k;qt=[];for(var I=W,Q;I!==null;){var ht=I;if(Q=ht.stateNode,ht=ht.tag,ht!==5&&ht!==26&&ht!==27||Q===null||Y===null||(ht=mo(I,Y),ht!=null&&qt.push(jo(I,ht,Q))),ue)break;I=I.return}0<qt.length&&(k=new $(k,wt,null,a,et),dt.push({event:k,listeners:qt}))}}if((n&7)===0){t:{if($=t==="mouseover"||t==="pointerover",k=t==="mouseout"||t==="pointerout",$&&a!==Bu&&(wt=a.relatedTarget||a.fromElement)&&(on(wt)||wt[me]))break t;(k||$)&&(wt=et.window===et?et:($=et.ownerDocument)?$.defaultView||$.parentWindow:window,k?($=a.relatedTarget||a.toElement,k=W,$=$?on($):null,$!==null&&(ue=f($),qt=$.tag,$!==ue||qt!==5&&qt!==27&&qt!==6)&&($=null)):(k=null,$=W),k!==$&&(qt=fm,ht="onMouseLeave",Y="onMouseEnter",I="mouse",(t==="pointerout"||t==="pointerover")&&(qt=dm,ht="onPointerLeave",Y="onPointerEnter",I="pointer"),ue=k==null?wt:ln(k),Q=$==null?wt:ln($),wt=new qt(ht,I+"leave",k,a,et),wt.target=ue,wt.relatedTarget=Q,ht=null,on(et)===W&&(qt=new qt(Y,I+"enter",$,a,et),qt.target=Q,qt.relatedTarget=ue,ht=qt),ue=ht,qt=k&&$?G(k,$,jy):null,k!==null&&c_(dt,wt,k,qt,!1),$!==null&&ue!==null&&c_(dt,ue,$,qt,!0)))}t:{if(k=W?ln(W):window,$=k.nodeName&&k.nodeName.toLowerCase(),$==="select"||$==="input"&&k.type==="file")var Ht=ym;else if(xm(k))if(Mm)Ht=JS;else{Ht=KS;var Me=ZS}else $=k.nodeName,!$||$.toLowerCase()!=="input"||k.type!=="checkbox"&&k.type!=="radio"?W&&Iu(W.elementType)&&(Ht=ym):Ht=QS;if(Ht&&(Ht=Ht(t,W))){Sm(dt,Ht,a,et);break t}Me&&Me(t,k,W)}switch(Me=W?ln(W):window,t){case"focusin":(xm(Me)||Me.contentEditable==="true")&&(is=Me,Ju=W,Eo=null);break;case"focusout":Eo=Ju=is=null;break;case"mousedown":$u=!0;break;case"contextmenu":case"mouseup":case"dragend":$u=!1,Dm(dt,a,et);break;case"selectionchange":if(ty)break;case"keydown":case"keyup":Dm(dt,a,et)}var Qt;if(Wu)t:{switch(t){case"compositionstart":var ee="onCompositionStart";break t;case"compositionend":ee="onCompositionEnd";break t;case"compositionupdate":ee="onCompositionUpdate";break t}ee=void 0}else ns?_m(t,a)&&(ee="onCompositionEnd"):t==="keydown"&&a.keyCode===229&&(ee="onCompositionStart");ee&&(pm&&a.locale!=="ko"&&(ns||ee!=="onCompositionStart"?ee==="onCompositionEnd"&&ns&&(Qt=cm()):(Ra=et,Vu="value"in Ra?Ra.value:Ra.textContent,ns=!0)),Me=Uc(W,ee),0<Me.length&&(ee=new hm(ee,t,null,a,et),dt.push({event:ee,listeners:Me}),Qt?ee.data=Qt:(Qt=vm(a),Qt!==null&&(ee.data=Qt)))),(Qt=XS?qS(t,a):YS(t,a))&&(ee=Uc(W,"onBeforeInput"),0<ee.length&&(Me=new hm("onBeforeInput","beforeinput",null,a,et),dt.push({event:Me,listeners:ee}),Me.data=Qt)),Xy(dt,t,W,a,et)}o_(dt,n)})}function jo(t,n,a){return{instance:t,listener:n,currentTarget:a}}function Uc(t,n){for(var a=n+"Capture",r=[];t!==null;){var c=t,u=c.stateNode;if(c=c.tag,c!==5&&c!==26&&c!==27||u===null||(c=mo(t,a),c!=null&&r.unshift(jo(t,c,u)),c=mo(t,n),c!=null&&r.push(jo(t,c,u))),t.tag===3)return r;t=t.return}return[]}function jy(t){if(t===null)return null;do t=t.return;while(t&&t.tag!==5&&t.tag!==27);return t||null}function c_(t,n,a,r,c){for(var u=n._reactName,m=[];a!==null&&a!==r;){var E=a,L=E.alternate,W=E.stateNode;if(E=E.tag,L!==null&&L===r)break;E!==5&&E!==26&&E!==27||W===null||(L=W,c?(W=mo(a,u),W!=null&&m.unshift(jo(a,W,L))):c||(W=mo(a,u),W!=null&&m.push(jo(a,W,L)))),a=a.return}m.length!==0&&t.push({event:n,listeners:m})}var Zy=/\r\n?/g,Ky=/\u0000|\uFFFD/g;function u_(t){return(typeof t=="string"?t:""+t).replace(Zy,`
`).replace(Ky,"")}function f_(t,n){return n=u_(n),u_(t)===n}function ze(t,n,a,r,c,u){switch(a){case"children":if(typeof r=="string")n==="body"||n==="textarea"&&r===""||$r(t,r);else if(typeof r=="number"||typeof r=="bigint")n!=="body"&&$r(t,""+r);else return;break;case"className":Tl(t,"class",r);break;case"tabIndex":Tl(t,"tabindex",r);break;case"dir":case"role":case"viewBox":case"width":case"height":Tl(t,a,r);break;case"style":sm(t,r,u);return;case"data":if(n!=="object"){Tl(t,"data",r);break}case"src":case"href":if(r===""&&(n!=="a"||a!=="href")){t.removeAttribute(a);break}if(r==null||typeof r=="function"||typeof r=="symbol"||typeof r=="boolean"){t.removeAttribute(a);break}r=bl(r),t.setAttribute(a,r);break;case"action":case"formAction":if(typeof r=="function"){t.setAttribute(a,"javascript:throw new Error('A React form was unexpectedly submitted. If you called form.submit() manually, consider using form.requestSubmit() instead. If you\\'re trying to use event.stopPropagation() in a submit event handler, consider also calling event.preventDefault().')");break}else typeof u=="function"&&(a==="formAction"?(n!=="input"&&ze(t,n,"name",c.name,c,null),ze(t,n,"formEncType",c.formEncType,c,null),ze(t,n,"formMethod",c.formMethod,c,null),ze(t,n,"formTarget",c.formTarget,c,null)):(ze(t,n,"encType",c.encType,c,null),ze(t,n,"method",c.method,c,null),ze(t,n,"target",c.target,c,null)));if(r==null||typeof r=="symbol"||typeof r=="boolean"){t.removeAttribute(a);break}r=bl(r),t.setAttribute(a,r);break;case"onClick":r!=null&&(t.onclick=zi);return;case"onScroll":r!=null&&Se("scroll",t);return;case"onScrollEnd":r!=null&&Se("scrollend",t);return;case"dangerouslySetInnerHTML":if(r!=null){if(typeof r!="object"||!("__html"in r))throw Error(s(61));if(a=r.__html,a!=null){if(c.children!=null)throw Error(s(60));(u!=null?u.__html:void 0)!==a&&(t.innerHTML=a)}}break;case"multiple":t.multiple=r&&typeof r!="function"&&typeof r!="symbol";break;case"muted":t.muted=r&&typeof r!="function"&&typeof r!="symbol";break;case"suppressContentEditableWarning":case"suppressHydrationWarning":case"defaultValue":case"defaultChecked":case"innerHTML":case"ref":break;case"autoFocus":break;case"xlinkHref":if(r==null||typeof r=="function"||typeof r=="boolean"||typeof r=="symbol"){t.removeAttribute("xlink:href");break}a=bl(r),t.setAttributeNS("http://www.w3.org/1999/xlink","xlink:href",a);break;case"contentEditable":case"spellCheck":case"draggable":case"value":case"autoReverse":case"externalResourcesRequired":case"focusable":case"preserveAlpha":r!=null&&typeof r!="function"&&typeof r!="symbol"?t.setAttribute(a,r):t.removeAttribute(a);break;case"inert":case"allowFullScreen":case"async":case"autoPlay":case"controls":case"credentialless":case"default":case"defer":case"disabled":case"disablePictureInPicture":case"disableRemotePlayback":case"formNoValidate":case"hidden":case"loop":case"noModule":case"noValidate":case"open":case"playsInline":case"readOnly":case"required":case"reversed":case"scoped":case"seamless":case"itemScope":r&&typeof r!="function"&&typeof r!="symbol"?t.setAttribute(a,""):t.removeAttribute(a);break;case"capture":case"download":r===!0?t.setAttribute(a,""):r!==!1&&r!=null&&typeof r!="function"&&typeof r!="symbol"?t.setAttribute(a,r):t.removeAttribute(a);break;case"cols":case"rows":case"size":case"span":r!=null&&typeof r!="function"&&typeof r!="symbol"&&!isNaN(r)&&1<=r?t.setAttribute(a,r):t.removeAttribute(a);break;case"rowSpan":case"start":r==null||typeof r=="function"||typeof r=="symbol"||isNaN(r)?t.removeAttribute(a):t.setAttribute(a,r);break;case"popover":Se("beforetoggle",t),Se("toggle",t),El(t,"popover",r);break;case"xlinkActuate":$i(t,"http://www.w3.org/1999/xlink","xlink:actuate",r);break;case"xlinkArcrole":$i(t,"http://www.w3.org/1999/xlink","xlink:arcrole",r);break;case"xlinkRole":$i(t,"http://www.w3.org/1999/xlink","xlink:role",r);break;case"xlinkShow":$i(t,"http://www.w3.org/1999/xlink","xlink:show",r);break;case"xlinkTitle":$i(t,"http://www.w3.org/1999/xlink","xlink:title",r);break;case"xlinkType":$i(t,"http://www.w3.org/1999/xlink","xlink:type",r);break;case"xmlBase":$i(t,"http://www.w3.org/XML/1998/namespace","xml:base",r);break;case"xmlLang":$i(t,"http://www.w3.org/XML/1998/namespace","xml:lang",r);break;case"xmlSpace":$i(t,"http://www.w3.org/XML/1998/namespace","xml:space",r);break;case"is":El(t,"is",r);break;case"innerText":case"textContent":return;default:if(!(2<a.length)||a[0]!=="o"&&a[0]!=="O"||a[1]!=="n"&&a[1]!=="N")a=mS.get(a)||a,El(t,a,r);else return}we=!0}function zh(t,n,a,r,c,u){switch(a){case"style":sm(t,r,u);return;case"dangerouslySetInnerHTML":if(r!=null){if(typeof r!="object"||!("__html"in r))throw Error(s(61));if(a=r.__html,a!=null){if(c.children!=null)throw Error(s(60));(u!=null?u.__html:void 0)!==a&&(t.innerHTML=a)}}break;case"children":if(typeof r=="string")$r(t,r);else if(typeof r=="number"||typeof r=="bigint")$r(t,""+r);else return;break;case"onScroll":r!=null&&Se("scroll",t);return;case"onScrollEnd":r!=null&&Se("scrollend",t);return;case"onClick":r!=null&&(t.onclick=zi);return;case"suppressContentEditableWarning":case"suppressHydrationWarning":case"innerHTML":case"ref":return;case"innerText":case"textContent":return;default:if(!Un.hasOwnProperty(a))t:{if(a[0]==="o"&&a[1]==="n"&&(c=a.endsWith("Capture"),u=a.slice(2,c?a.length-7:void 0),n=t[Bt]||null,n=n!=null?n[a]:null,typeof n=="function"&&t.removeEventListener(u,n,c),typeof r=="function")){typeof n!="function"&&n!==null&&(a in t?t[a]=null:t.hasAttribute(a)&&t.removeAttribute(a)),t.addEventListener(u,r,c);break t}we=!0,a in t?t[a]=r:r===!0?t.setAttribute(a,""):El(t,a,r)}return}we=!0}function Mn(t,n,a){switch(n){case"div":case"span":case"svg":case"path":case"a":case"g":case"p":case"li":break;case"img":Se("error",t),Se("load",t);var r=!1,c=!1,u;for(u in a)if(a.hasOwnProperty(u)){var m=a[u];if(m!=null)switch(u){case"src":r=!0;break;case"srcSet":c=!0;break;case"children":case"dangerouslySetInnerHTML":throw Error(s(137,n));default:ze(t,n,u,m,a,null)}}c&&ze(t,n,"srcSet",a.srcSet,a,null),r&&ze(t,n,"src",a.src,a,null);return;case"input":Se("invalid",t);var E=u=m=c=null,L=null,W=null;for(r in a)if(a.hasOwnProperty(r)){var et=a[r];if(et!=null)switch(r){case"name":c=et;break;case"type":m=et;break;case"checked":L=et;break;case"defaultChecked":W=et;break;case"value":u=et;break;case"defaultValue":E=et;break;case"children":case"dangerouslySetInnerHTML":if(et!=null)throw Error(s(137,n));break;default:ze(t,n,r,et,a,null)}}nm(t,u,E,L,W,m,c,!1);return;case"select":Se("invalid",t),r=m=u=null;for(c in a)if(a.hasOwnProperty(c)&&(E=a[c],E!=null))switch(c){case"value":u=E;break;case"defaultValue":m=E;break;case"multiple":r=E;default:ze(t,n,c,E,a,null)}n=u,a=m,t.multiple=!!r,n!=null?Jr(t,!!r,n,!1):a!=null&&Jr(t,!!r,a,!0);return;case"textarea":Se("invalid",t),u=c=r=null;for(m in a)if(a.hasOwnProperty(m)&&(E=a[m],E!=null))switch(m){case"value":r=E;break;case"defaultValue":c=E;break;case"children":u=E;break;case"dangerouslySetInnerHTML":if(E!=null)throw Error(s(91));break;default:ze(t,n,m,E,a,null)}am(t,r,c,u);return;case"option":for(L in a)if(a.hasOwnProperty(L)&&(r=a[L],r!=null))switch(L){case"selected":t.selected=r&&typeof r!="function"&&typeof r!="symbol";break;default:ze(t,n,L,r,a,null)}return;case"dialog":Se("beforetoggle",t),Se("toggle",t),Se("cancel",t),Se("close",t);break;case"iframe":case"object":Se("load",t);break;case"video":case"audio":for(r=0;r<Wo.length;r++)Se(Wo[r],t);break;case"image":Se("error",t),Se("load",t);break;case"details":Se("toggle",t);break;case"embed":case"source":case"link":Se("error",t),Se("load",t);case"area":case"base":case"br":case"col":case"hr":case"keygen":case"meta":case"param":case"track":case"wbr":case"menuitem":for(W in a)if(a.hasOwnProperty(W)&&(r=a[W],r!=null))switch(W){case"children":case"dangerouslySetInnerHTML":throw Error(s(137,n));default:ze(t,n,W,r,a,null)}return;default:if(Iu(n)){for(et in a)a.hasOwnProperty(et)&&(r=a[et],r!==void 0&&zh(t,n,et,r,a,void 0));return}}for(E in a)a.hasOwnProperty(E)&&(r=a[E],r!=null&&ze(t,n,E,r,a,null))}var Qy={};function Jy(t,n,a,r){switch(n){case"div":case"span":case"svg":case"path":case"a":case"g":case"p":case"li":break;case"input":var c=null,u=null,m=null,E=null,L=null,W=null,et=null;for($ in a){var dt=a[$];if(a.hasOwnProperty($)&&dt!=null)switch($){case"checked":break;case"value":break;case"defaultValue":L=dt;default:r.hasOwnProperty($)||ze(t,n,$,null,r,dt)}}for(var k in r){var $=r[k];if(dt=a[k],r.hasOwnProperty(k)&&($!=null||dt!=null))switch(k){case"type":$!==dt&&(we=!0),u=$;break;case"name":$!==dt&&(we=!0),c=$;break;case"checked":$!==dt&&(we=!0),W=$;break;case"defaultChecked":$!==dt&&(we=!0),et=$;break;case"value":$!==dt&&(we=!0),m=$;break;case"defaultValue":$!==dt&&(we=!0),E=$;break;case"children":case"dangerouslySetInnerHTML":if($!=null)throw Error(s(137,n));break;default:$!==dt&&ze(t,n,k,$,r,dt)}}Pu(t,m,E,L,W,et,u,c);return;case"select":$=m=E=k=null;for(u in a)if(L=a[u],a.hasOwnProperty(u)&&L!=null)switch(u){case"value":break;case"multiple":$=L;default:r.hasOwnProperty(u)||ze(t,n,u,null,r,L)}for(c in r)if(u=r[c],L=a[c],r.hasOwnProperty(c)&&(u!=null||L!=null))switch(c){case"value":u!==L&&(we=!0),k=u;break;case"defaultValue":u!==L&&(we=!0),E=u;break;case"multiple":u!==L&&(we=!0),m=u;default:u!==L&&ze(t,n,c,u,r,L)}n=E,a=m,r=$,k!=null?Jr(t,!!a,k,!1):!!r!=!!a&&(n!=null?Jr(t,!!a,n,!0):Jr(t,!!a,a?[]:"",!1));return;case"textarea":$=k=null;for(E in a)if(c=a[E],a.hasOwnProperty(E)&&c!=null&&!r.hasOwnProperty(E))switch(E){case"value":break;case"children":break;default:ze(t,n,E,null,r,c)}for(m in r)if(c=r[m],u=a[m],r.hasOwnProperty(m)&&(c!=null||u!=null))switch(m){case"value":c!==u&&(we=!0),k=c;break;case"defaultValue":c!==u&&(we=!0),$=c;break;case"children":break;case"dangerouslySetInnerHTML":if(c!=null)throw Error(s(91));break;default:c!==u&&ze(t,n,m,c,r,u)}im(t,k,$);return;case"option":for(var wt in a)if(k=a[wt],a.hasOwnProperty(wt)&&k!=null&&!r.hasOwnProperty(wt))switch(wt){case"selected":t.selected=!1;break;default:ze(t,n,wt,null,r,k)}for(L in r)if(k=r[L],$=a[L],r.hasOwnProperty(L)&&k!==$&&(k!=null||$!=null))switch(L){case"selected":k!==$&&(we=!0),t.selected=k&&typeof k!="function"&&typeof k!="symbol";break;default:ze(t,n,L,k,r,$)}return;case"img":case"link":case"area":case"base":case"br":case"col":case"embed":case"hr":case"keygen":case"meta":case"param":case"source":case"track":case"wbr":case"menuitem":for(var qt in a)k=a[qt],a.hasOwnProperty(qt)&&k!=null&&!r.hasOwnProperty(qt)&&ze(t,n,qt,null,r,k);for(W in r)if(k=r[W],$=a[W],r.hasOwnProperty(W)&&k!==$&&(k!=null||$!=null))switch(W){case"children":case"dangerouslySetInnerHTML":if(k!=null)throw Error(s(137,n));break;default:ze(t,n,W,k,r,$)}return;default:if(Iu(n)){for(var ue in a)k=a[ue],a.hasOwnProperty(ue)&&k!==void 0&&!r.hasOwnProperty(ue)&&zh(t,n,ue,void 0,r,k);for(et in r)k=r[et],$=a[et],!r.hasOwnProperty(et)||k===$||k===void 0&&$===void 0||zh(t,n,et,k,r,$);return}}for(var Y in a)k=a[Y],a.hasOwnProperty(Y)&&k!=null&&!r.hasOwnProperty(Y)&&ze(t,n,Y,null,r,k);for(dt in r)k=r[dt],$=a[dt],!r.hasOwnProperty(dt)||k===$||k==null&&$==null||ze(t,n,dt,k,r,$)}function h_(t){switch(t){case"css":case"script":case"font":case"img":case"image":case"input":case"link":return!0;default:return!1}}function $y(){if(typeof performance.getEntriesByType=="function"){for(var t=0,n=0,a=performance.getEntriesByType("resource"),r=0;r<a.length;r++){var c=a[r],u=c.transferSize,m=c.initiatorType,E=c.duration;if(u&&E&&h_(m)){for(m=0,E=c.responseEnd,r+=1;r<a.length;r++){var L=a[r],W=L.startTime;if(W>E)break;var et=L.transferSize,dt=L.initiatorType;et&&h_(dt)&&(L=L.responseEnd,m+=et*(L<E?1:(E-W)/(L-W)))}if(--r,n+=8*(u+m)/(c.duration/1e3),t++,10<t)break}}if(0<t)return n/t/1e6}return navigator.connection&&(t=navigator.connection.downlink,typeof t=="number")?t:5}var Ih=null,Bh=null;function Zo(t){return t.nodeType===9?t:t.ownerDocument}function d_(t){switch(t){case"http://www.w3.org/2000/svg":return 1;case"http://www.w3.org/1998/Math/MathML":return 2;default:return 0}}function p_(t,n){if(t===0)switch(n){case"svg":return 1;case"math":return 2;default:return 0}return t===1&&n==="foreignObject"?0:t}function m_(t,n,a,r){return a=Zo(a).createElement(t),a[Kt]=r,a[Bt]=n,Mn(a,t,n),oe(a),a}function Fh(t,n){return t==="textarea"||t==="noscript"||typeof n.children=="string"||typeof n.children=="number"||typeof n.children=="bigint"||typeof n.dangerouslySetInnerHTML=="object"&&n.dangerouslySetInnerHTML!==null&&n.dangerouslySetInnerHTML.__html!=null}var Hh=null;function tM(){var t=window.event;return t&&t.type==="popstate"?t===Hh?!1:(Hh=t,!0):(Hh=null,!1)}var Gh=typeof setTimeout=="function"?setTimeout:void 0,eM=typeof clearTimeout=="function"?clearTimeout:void 0,g_=typeof Promise=="function"?Promise:void 0,__=typeof requestAnimationFrame=="function"?requestAnimationFrame:Gh,nM=typeof queueMicrotask=="function"?queueMicrotask:typeof g_<"u"?function(t){return g_.resolve(null).then(t).catch(iM)}:Gh;function iM(t){setTimeout(function(){throw t})}function Wa(t){return t==="head"}function v_(t,n){var a=n,r=0;do{var c=a.nextSibling;if(t.removeChild(a),c&&c.nodeType===8)if(a=c.data,a==="/$"||a==="/&"){if(r===0){t.removeChild(c),zs(n);return}r--}else if(a==="$"||a==="$?"||a==="$~"||a==="$!"||a==="&")r++;else if(a==="html")Zh(t.ownerDocument.documentElement);else if(a==="head"){a=t.ownerDocument.head,Zh(a);for(var u=a.firstChild;u;){var m=u.nextSibling,E=u.nodeName;u[Yt]||E==="SCRIPT"||E==="STYLE"||E==="LINK"&&u.rel.toLowerCase()==="stylesheet"||a.removeChild(u),u=m}}else a==="body"&&Zh(t.ownerDocument.body);a=c}while(a);zs(n)}function x_(t,n){var a=t;t=0;do{var r=a.nextSibling;if(a.nodeType===1?n?(a._stashedDisplay=a.style.display,a.style.display="none"):(a.style.display=a._stashedDisplay||"",a.getAttribute("style")===""&&a.removeAttribute("style")):a.nodeType===3&&(n?(a._stashedText=a.nodeValue,a.nodeValue=""):a.nodeValue=a._stashedText||""),r&&r.nodeType===8)if(a=r.data,a==="/$"){if(t===0)break;t--}else a!=="$"&&a!=="$?"&&a!=="$~"&&a!=="$!"||t++;a=r}while(a)}function S_(t,n,a){if(n=CSS.escape(n)!==n?"r-"+btoa(n).replace(/=/g,""):n,t.style.viewTransitionName=n,a!=null&&(t.style.viewTransitionClass=a),a=getComputedStyle(t),a.display==="inline"){if(n=t.getClientRects(),n.length===1)var r=1;else for(var c=r=0;c<n.length;c++){var u=n[c];0<u.width&&0<u.height&&r++}r===1&&(t=t.style,t.display=n.length===1?"inline-block":"block",t.marginTop="-"+a.paddingTop,t.marginBottom="-"+a.paddingBottom)}}function y_(t,n){t=t.style,n=n.style;var a=n!=null?n.hasOwnProperty("viewTransitionName")?n.viewTransitionName:n.hasOwnProperty("view-transition-name")?n["view-transition-name"]:null:null;t.viewTransitionName=a==null||typeof a=="boolean"?"":(""+a).trim(),a=n!=null?n.hasOwnProperty("viewTransitionClass")?n.viewTransitionClass:n.hasOwnProperty("view-transition-class")?n["view-transition-class"]:null:null,t.viewTransitionClass=a==null||typeof a=="boolean"?"":(""+a).trim(),t.display==="inline-block"&&(n==null?t.display=t.margin="":(a=n.display,t.display=a==null||typeof a=="boolean"?"":a,a=n.margin,a!=null?t.margin=a:(a=n.hasOwnProperty("marginTop")?n.marginTop:n["margin-top"],t.marginTop=a==null||typeof a=="boolean"?"":a,n=n.hasOwnProperty("marginBottom")?n.marginBottom:n["margin-bottom"],t.marginBottom=n==null||typeof n=="boolean"?"":n)))}function aM(t,n,a){return a=a.ownerDocument.defaultView,{rect:t,abs:n.position==="absolute"||n.position==="fixed",clip:n.clipPath!=="none"||n.overflow!=="visible"||n.filter!=="none"||n.mask!=="none"||n.mask!=="none"||n.borderRadius!=="0px",view:0<=t.bottom&&0<=t.right&&t.top<=a.innerHeight&&t.left<=a.innerWidth}}function Vh(t){var n=t.getBoundingClientRect(),a=getComputedStyle(t);return aM(n,a,t)}function rM(t){return t.documentElement.clientHeight}function sM(t){this.addEventListener("load",t),this.addEventListener("error",t)}function oM(t,n,a,r,c,u,m,E,L){var W=n.nodeType===9?n:n.ownerDocument;try{var et=W.startViewTransition({update:function(){var k=W.defaultView,$=k.navigation&&k.navigation.transition,wt=W.fonts.status;r();var qt=[];if(wt==="loaded"&&(rM(W),W.fonts.status==="loading"&&qt.push(W.fonts.ready)),wt=qt.length,t!==null)for(var ue=t.suspenseyImages,Y=0,I=0;I<ue.length;I++){var Q=ue[I];if(!Q.complete){var ht=Q.getBoundingClientRect();if(0<ht.bottom&&0<ht.right&&ht.top<k.innerHeight&&ht.left<k.innerWidth){if(Y+=V_(Q),Y>Oc){qt.length=wt;break}Q=new Promise(sM.bind(Q)),qt.push(Q)}}}if(0<qt.length)return k=Promise.race([Promise.all(qt),new Promise(function(Ht){return setTimeout(Ht,500)})]).then(c,c),($?Promise.allSettled([$.finished,k]):k).then(u,u);if(c(),$)return $.finished.then(u,u);u()},types:a});W.__reactViewTransition=et;var dt=[];return et.ready.then(function(){for(var k=W.documentElement.getAnimations({subtree:!0}),$=0;$<k.length;$++){var wt=k[$],qt=wt.effect,ue=qt.pseudoElement;if(ue!=null&&ue.startsWith("::view-transition")){dt.push(wt),wt=qt.getKeyframes();for(var Y=ue=void 0,I=!0,Q=0;Q<wt.length;Q++){var ht=wt[Q],Ht=ht.width;if(ue===void 0)ue=Ht;else if(ue!==Ht){I=!1;break}if(Ht=ht.height,Y===void 0)Y=Ht;else if(Y!==Ht){I=!1;break}delete ht.width,delete ht.height,ht.transform==="none"&&delete ht.transform}I&&ue!==void 0&&Y!==void 0&&(qt.setKeyframes(wt),I=getComputedStyle(qt.target,qt.pseudoElement),I.width!==ue||I.height!==Y)&&(I=wt[0],I.width=ue,I.height=Y,I=wt[wt.length-1],I.width=ue,I.height=Y,qt.setKeyframes(wt))}}m()},function(k){W.__reactViewTransition===et&&(W.__reactViewTransition=null);try{if(typeof k=="object"&&k!==null)switch(k.name){case"InvalidStateError":(k.message==="View transition was skipped because document visibility state is hidden."||k.message==="Skipping view transition because document visibility state has become hidden."||k.message==="Skipping view transition because viewport size changed."||k.message==="Transition was aborted because of invalid state")&&(k=null)}k!==null&&L(k)}finally{r(),c(),m()}}),et.finished.finally(function(){for(var k=0;k<dt.length;k++)dt[k].cancel();W.__reactViewTransition===et&&(W.__reactViewTransition=null),E()}),et}catch{return r(),c(),m(),null}}function Pr(t,n){this._scope=document.documentElement,this._selector="::view-transition-"+t+"("+n+")"}Pr.prototype.animate=function(t,n){return n=typeof n=="number"?{duration:n}:O({},n),n.pseudoElement=this._selector,this._scope.animate(t,n)},Pr.prototype.getAnimations=function(){for(var t=this._scope,n=this._selector,a=t.getAnimations({subtree:!0}),r=[],c=0;c<a.length;c++){var u=a[c].effect;u!==null&&u.target===t&&u.pseudoElement===n&&r.push(a[c])}return r},Pr.prototype.getComputedStyle=function(){return getComputedStyle(this._scope,this._selector)};function M_(t){return{name:t,group:new Pr("group",t),imagePair:new Pr("image-pair",t),old:new Pr("old",t),new:new Pr("new",t)}}function ai(t){this._fragmentFiber=t,this._observers=this._eventListeners=null}ai.prototype.addEventListener=function(t,n,a){var r=null,c=null;if(!(a!=null&&typeof a!="boolean"&&(r=a.signal||null,r!==null&&r.aborted))){this._eventListeners===null&&(this._eventListeners=[]);var u=this._eventListeners;if(T_(u,t,n,a)===-1){var m=this,E=n;a!=null&&typeof a!="boolean"&&a.once===!0&&(E=function(L){m.removeEventListener(t,n,a),typeof n=="function"?n.call(this,L):n.handleEvent(L)}),r!==null&&(c=m.removeEventListener.bind(m,t,n,a),r.addEventListener("abort",c,{once:!0}),c=r.removeEventListener.bind(r,"abort",c)),r=Ds(a),u.push({type:t,listener:n,optionsOrUseCapture:a,attachedListener:E,cleanup:c}),g(this._fragmentFiber.child,!1,lM,t,E,r)}this._eventListeners=u}};function lM(t,n,a,r){return y(t).addEventListener(n,a,r),!1}ai.prototype.removeEventListener=function(t,n,a){var r=this._eventListeners;if(r!==null&&(n=T_(r,t,n,a),n!==-1)){var c=r[n];a=c.attachedListener;var u=c.cleanup;c=Ds(c.optionsOrUseCapture),g(this._fragmentFiber.child,!1,cM,t,a,c),r.splice(n,1),u!==null&&u()}};function cM(t,n,a,r){return y(t).removeEventListener(n,a,r),!1}function Ds(t){return t!=null&&typeof t!="boolean"&&(t.once===!0||t.signal instanceof AbortSignal)?{capture:t.capture,passive:t.passive}:t}function E_(t){return t==null?"c=0":typeof t=="boolean"?"c="+(t?"1":"0"):"c="+(t.capture?"1":"0")}function T_(t,n,a,r){if(t.length===0)return-1;r=E_(r);for(var c=0;c<t.length;c++){var u=t[c];if(u.type===n&&u.listener===a&&E_(u.optionsOrUseCapture)===r)return c}return-1}ai.prototype.dispatchEvent=function(t){var n=S(this._fragmentFiber);if(n===null)return!0;n=y(n);var a=this._eventListeners;if(a!==null&&0<a.length||!t.bubbles){var r=n.nodeType===9?n.createComment(""):document.createTextNode("");if(a)for(var c=0;c<a.length;c++){var u=a[c];r.addEventListener(u.type,u.attachedListener,Ds(u.optionsOrUseCapture))}if(n.appendChild(r),t=r.dispatchEvent(t),a)for(c=0;c<a.length;c++)u=a[c],r.removeEventListener(u.type,u.attachedListener,Ds(u.optionsOrUseCapture));return n.removeChild(r),t}return n.dispatchEvent(t)},ai.prototype.focus=function(t){g(this._fragmentFiber.child,!0,b_,t,void 0,void 0)};function b_(t,n){return t.tag===6?!1:(t=y(t),yM(t,n))}ai.prototype.focusLast=function(t){var n=[];g(this._fragmentFiber.child,!0,kh,n,void 0,void 0);for(var a=n.length-1;0<=a&&!b_(n[a],t);a--);};function kh(t,n){return n.push(t),!1}ai.prototype.blur=function(){var t=S(this._fragmentFiber);t!==null&&(t=y(t),t=Zo(t).activeElement,t!==null&&g(this._fragmentFiber.child,!1,uM,t,void 0,void 0))};function uM(t,n){return t.tag===6?!1:(t=y(t),t===n||t.contains(n)?(n.blur(),!0):!1)}ai.prototype.observeUsing=function(t){this._observers===null&&(this._observers=new Set),this._observers.add(t),g(this._fragmentFiber.child,!1,fM,t,void 0,void 0)};function fM(t,n){return t.tag===6||(t=y(t),n.observe(t)),!1}ai.prototype.unobserveUsing=function(t){var n=this._observers;if(n!==null&&n.has(t)){n.delete(t),g(this._fragmentFiber.child,!1,hM,t,void 0,void 0);for(var a=n=0;a<Ri.length;a++){var r=Ri[a];r.fragmentInstance===this&&r.observer===t?t.unobserve(r.instance):Ri[n++]=r}Ri.length=n}};function hM(t,n){return t.tag===6||(t=y(t),n.unobserve(t)),!1}var Ri=[],Xh=!1;function dM(t,n,a){Ri.push({fragmentInstance:t,observer:n,instance:a}),Xh||(Xh=!0,MM(function(){Xh=!1;var r=Ri;Ri=[];for(var c=0;c<r.length;c++){var u=r[c];u.observer.unobserve(u.instance)}}))}ai.prototype.getClientRects=function(){var t=[];return g(this._fragmentFiber.child,!1,pM,t,void 0,void 0),t};function pM(t,n){if(t.tag===6){t=t.stateNode;var a=t.ownerDocument.createRange();a.selectNodeContents(t),n.push.apply(n,a.getClientRects())}else t=y(t),n.push.apply(n,t.getClientRects());return!1}ai.prototype.getRootNode=function(t){var n=S(this._fragmentFiber);return n===null?this:y(n).getRootNode(t)},ai.prototype.compareDocumentPosition=function(t){var n=S(this._fragmentFiber);if(n===null)return Node.DOCUMENT_POSITION_DISCONNECTED;var a=[];g(this._fragmentFiber.child,!1,kh,a,void 0,void 0);var r=y(n);if(a.length===0){if(a=r,M(this._fragmentFiber)){t:{for(n=this._fragmentFiber.return;n!==null;){if(n.tag===4){n=n.stateNode.containerInfo;break t}if(n.tag===3||n.tag===5||n.tag===27)break;n=n.return}n=null}n!=null&&(a=n)}n=this._fragmentFiber;var c=r=a.compareDocumentPosition(t);return a===t?c=Node.DOCUMENT_POSITION_CONTAINS:r&Node.DOCUMENT_POSITION_CONTAINED_BY&&(a=b(n)[1],a===null?c=Node.DOCUMENT_POSITION_PRECEDING:(t=y(a).compareDocumentPosition(t),c=t===0||t&Node.DOCUMENT_POSITION_FOLLOWING?Node.DOCUMENT_POSITION_FOLLOWING:Node.DOCUMENT_POSITION_PRECEDING)),c|=Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC}n=y(a[0]),c=y(a[a.length-1]);var u=M(this._fragmentFiber)?n.parentElement:r;if(u==null)return Node.DOCUMENT_POSITION_DISCONNECTED;r=u.compareDocumentPosition(n)&Node.DOCUMENT_POSITION_CONTAINED_BY,u=u.compareDocumentPosition(c)&Node.DOCUMENT_POSITION_CONTAINED_BY;var m=n.compareDocumentPosition(t),E=c.compareDocumentPosition(t),L=m&Node.DOCUMENT_POSITION_CONTAINED_BY||E&Node.DOCUMENT_POSITION_CONTAINED_BY;return E=r&&u&&m&Node.DOCUMENT_POSITION_FOLLOWING&&E&Node.DOCUMENT_POSITION_PRECEDING,n=r&&n===t||u&&c===t||L||E?Node.DOCUMENT_POSITION_CONTAINED_BY:!r&&n===t||!u&&c===t?Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC:m,n&Node.DOCUMENT_POSITION_DISCONNECTED||n&Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC||mM(n,this._fragmentFiber,a[0],a[a.length-1],t)?n:Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC};function mM(t,n,a,r,c){var u=on(c);if(t&Node.DOCUMENT_POSITION_CONTAINED_BY){if(a=!!u)t:{for(;u!==null;){if(u.tag===7&&(u===n||u.alternate===n)){a=!0;break t}u=u.return}a=!1}return a}if(t&Node.DOCUMENT_POSITION_CONTAINS){if(u===null)return u=c.ownerDocument,c===u||c===u.documentElement||c===u.body;t:{for(u=n,n=S(n);u!==null;){if(!(u.tag!==5&&u.tag!==3&&u.tag!==27||u!==n&&u.alternate!==n)){u=!0;break t}u=u.return}u=!1}return u}return t&Node.DOCUMENT_POSITION_PRECEDING?((n=!!u)&&!(n=u===a)&&(n=G(a,u,nt),n===null?n=!1:(g(n,!0,P,u,a),u=x,x=null,n=u!==null)),n):t&Node.DOCUMENT_POSITION_FOLLOWING?((n=!!u)&&!(n=u===r)&&(n=G(r,u,nt),n===null?n=!1:(g(n,!0,U,u,r),u=x,z=x=null,n=u!==null)),n):!1}function A_(t,n){var a=t.ownerDocument.createRange();a.selectNodeContents(t),t=a.getBoundingClientRect(),window.scrollTo(window.scrollX+t.left,n?window.scrollY+t.top:window.scrollY+t.bottom-window.innerHeight)}ai.prototype.scrollIntoView=function(t){if(typeof t=="object")throw Error(s(566));var n=[];g(this._fragmentFiber.child,!1,kh,n,void 0,void 0);var a=t!==!1;if(n.length===0){var r=b(this._fragmentFiber);if(r=a?r[1]||r[0]||S(this._fragmentFiber):r[0]||r[1],r===null)return;if(r.tag===6){t=y(r),A_(t,a);return}if(r=y(r),r.nodeType!==9){if(r.nodeType===11){a="host"in r?r.host:null,a!==null&&a.scrollIntoView(t);return}r.scrollIntoView(t)}}for(r=a?n.length-1:0;r!==(a?-1:n.length);){var c=n[r];c.tag===6?(c=y(c),A_(c,a)):y(c).scrollIntoView(t),r+=a?-1:1}};function gM(t,n){return t=y(t),R_(t,n),!1}function R_(t,n){t.reactFragments==null&&(t.reactFragments=new Set),t.reactFragments.add(n)}function C_(t,n){var a=n._eventListeners;if(a!==null)for(var r=0;r<a.length;r++){var c=a[r];t.addEventListener(c.type,c.attachedListener,Ds(c.optionsOrUseCapture))}t.nodeType!==3&&(a=n._observers,a!==null&&a.forEach(function(u){for(var m=0,E=0;E<Ri.length;E++){var L=Ri[E];(L.fragmentInstance!==n||L.observer!==u||L.instance!==t)&&(Ri[m++]=L)}Ri.length=m,u.observe(t)}),R_(t,n))}function _M(t,n){var a=n._eventListeners;if(a!==null)for(var r=0;r<a.length;r++){var c=a[r];t.removeEventListener(c.type,c.attachedListener,Ds(c.optionsOrUseCapture))}t.nodeType!==3&&(a=n._observers,a!==null&&a.forEach(function(u){typeof u.rootMargin=="string"?dM(n,u,t):u.unobserve(t)}),t.reactFragments!=null&&t.reactFragments.delete(n))}function qh(t){var n=t.firstChild;for(n&&n.nodeType===10&&(n=n.nextSibling);n;){var a=n;switch(n=n.nextSibling,a.nodeName){case"HTML":case"HEAD":case"BODY":qh(a),be(a);continue;case"SCRIPT":case"STYLE":continue;case"LINK":if(a.rel.toLowerCase()==="stylesheet")continue}t.removeChild(a)}}function vM(t,n,a,r){for(;t.nodeType===1;){var c=a;if(t.nodeName.toLowerCase()!==n.toLowerCase()){if(!r&&(t.nodeName!=="INPUT"||t.type!=="hidden"))break}else if(r){if(!t[Yt])switch(n){case"meta":if(!t.hasAttribute("itemprop"))break;return t;case"link":if(u=t.getAttribute("rel"),u==="stylesheet"&&t.hasAttribute("data-precedence"))break;if(u!==c.rel||t.getAttribute("href")!==(c.href==null||c.href===""?null:c.href)||t.getAttribute("crossorigin")!==(c.crossOrigin==null?null:c.crossOrigin)||t.getAttribute("title")!==(c.title==null?null:c.title))break;return t;case"style":if(t.hasAttribute("data-precedence"))break;return t;case"script":if(u=t.getAttribute("src"),(u!==(c.src==null?null:c.src)||t.getAttribute("type")!==(c.type==null?null:c.type)||t.getAttribute("crossorigin")!==(c.crossOrigin==null?null:c.crossOrigin))&&u&&t.hasAttribute("async")&&!t.hasAttribute("itemprop"))break;return t;default:return t}}else if(n==="input"&&t.type==="hidden"){var u=c.name==null?null:""+c.name;if(c.type==="hidden"&&t.getAttribute("name")===u)return t}else return t;if(t=gi(t.nextSibling),t===null)break}return null}function xM(t,n,a){if(n==="")return null;for(;t.nodeType!==3;)if((t.nodeType!==1||t.nodeName!=="INPUT"||t.type!=="hidden")&&!a||(t=gi(t.nextSibling),t===null))return null;return t}function w_(t,n){for(;t.nodeType!==8;)if((t.nodeType!==1||t.nodeName!=="INPUT"||t.type!=="hidden")&&!n||(t=gi(t.nextSibling),t===null))return null;return t}function Yh(t){return t.data==="$?"||t.data==="$~"}function Wh(t){return t.data==="$!"||t.data==="$?"&&t.ownerDocument.readyState!=="loading"}function SM(t,n){var a=t.ownerDocument;if(t.data==="$~")t._reactRetry=n;else if(t.data!=="$?"||a.readyState!=="loading")n();else{var r=function(){n(),a.removeEventListener("DOMContentLoaded",r)};a.addEventListener("DOMContentLoaded",r),t._reactRetry=r}}function gi(t){for(;t!=null;t=t.nextSibling){var n=t.nodeType;if(n===1||n===3)break;if(n===8){if(n=t.data,n==="$"||n==="$!"||n==="$?"||n==="$~"||n==="&"||n==="F!"||n==="F")break;if(n==="/$"||n==="/&")return null}}return t}var jh=null;function D_(t){t=t.nextSibling;for(var n=0;t;){if(t.nodeType===8){var a=t.data;if(a==="/$"||a==="/&"){if(n===0)return gi(t.nextSibling);n--}else a!=="$"&&a!=="$!"&&a!=="$?"&&a!=="$~"&&a!=="&"||n++}t=t.nextSibling}return null}function U_(t){t=t.previousSibling;for(var n=0;t;){if(t.nodeType===8){var a=t.data;if(a==="$"||a==="$!"||a==="$?"||a==="$~"||a==="&"){if(n===0)return t;n--}else a!=="/$"&&a!=="/&"||n++}t=t.previousSibling}return null}function yM(t,n){function a(){r=!0}if(t.ownerDocument.activeElement===t)return!0;var r=!1;try{t.ownerDocument.addEventListener("focus",a,!0),(t.focus||HTMLElement.prototype.focus).call(t,n)}finally{t.ownerDocument.removeEventListener("focus",a,!0)}return r}function MM(t){__(function(){__(function(n){return t(n)})})}function N_(t,n,a){switch(n=Zo(a),t){case"html":if(t=n.documentElement,!t)throw Error(s(452));return t;case"head":if(t=n.head,!t)throw Error(s(453));return t;case"body":if(t=n.body,!t)throw Error(s(454));return t;default:throw Error(s(451))}}function L_(t,n,a){for(var r in a){var c=a[r];a.hasOwnProperty(r)&&c!=null&&ze(t,n,r,null,Qy,c)}a.dangerouslySetInnerHTML!=null&&(t.textContent=""),t.onclick===zi&&(t.onclick=null),be(t)}function Zh(t){for(var n=t.attributes;n.length;)t.removeAttributeNode(n[0]);be(t)}var _i=new Map,O_=new Set;function Ko(t){if(typeof t.getRootNode=="function"){var n=t.getRootNode();if(n.nodeType===9||n.nodeType===11)return n}return t.nodeType===9?t:t.ownerDocument}var ha=At.d;At.d={f:EM,r:TM,D:bM,C:AM,L:RM,m:CM,X:DM,S:wM,M:UM};function EM(){var t=ha.f(),n=bc();return t||n}function TM(t){var n=Zn(t);n!==null&&n.tag===5&&n.type==="form"?zg(n):ha.r(t)}var Us=typeof document>"u"?null:document;function P_(t,n,a){var r=Us;if(r&&typeof n=="string"&&n){var c=ci(n);c='link[rel="'+t+'"][href="'+c+'"]',typeof a=="string"&&(c+='[crossorigin="'+a+'"]'),O_.has(c)||(O_.add(c),t={rel:t,crossOrigin:a,href:n},r.querySelector(c)===null&&(n=r.createElement("link"),Mn(n,"link",t),oe(n),r.head.appendChild(n)))}}function bM(t){ha.D(t),P_("dns-prefetch",t,null)}function AM(t,n){ha.C(t,n),P_("preconnect",t,n)}function RM(t,n,a){ha.L(t,n,a);var r=Us;if(r&&t&&n){var c='link[rel="preload"][as="'+ci(n)+'"]';n==="image"&&a&&a.imageSrcSet?(c+='[imagesrcset="'+ci(a.imageSrcSet)+'"]',typeof a.imageSizes=="string"&&(c+='[imagesizes="'+ci(a.imageSizes)+'"]')):c+='[href="'+ci(t)+'"]';var u=c;switch(n){case"style":u=Ns(t);break;case"script":u=Ls(t)}if(!(_i.has(u)||(t=O({rel:"preload",href:n==="image"&&a&&a.imageSrcSet?void 0:t,as:n},a),_i.set(u,t),r.querySelector(c)!==null||n==="style"&&r.querySelector(Qo(u))||n==="script"&&r.querySelector(Jo(u))))){var m=r.createElement("link");Mn(m,"link",t),n==="style"&&(m[Bn]=!0,m.onload=m.onerror=function(){Kn(m)}),oe(m),r.head.appendChild(m)}}}function CM(t,n){ha.m(t,n);var a=Us;if(a&&t){var r=n&&typeof n.as=="string"?n.as:"script",c='link[rel="modulepreload"][as="'+ci(r)+'"][href="'+ci(t)+'"]',u=c;switch(r){case"audioworklet":case"paintworklet":case"serviceworker":case"sharedworker":case"worker":case"script":u=Ls(t)}if(!_i.has(u)&&(t=O({rel:"modulepreload",href:t},n),_i.set(u,t),a.querySelector(c)===null)){switch(r){case"audioworklet":case"paintworklet":case"serviceworker":case"sharedworker":case"worker":case"script":if(a.querySelector(Jo(u)))return}r=a.createElement("link"),Mn(r,"link",t),oe(r),a.head.appendChild(r)}}}function wM(t,n,a){ha.S(t,n,a);var r=Us;if(r&&t){var c=li(r).hoistableStyles,u=Ns(t);n=n||"default";var m=c.get(u);if(!m){var E={loading:0,preload:null};if(m=r.querySelector(Qo(u)))E.loading=5;else{t=O({rel:"stylesheet",href:t,"data-precedence":n},a),(a=_i.get(u))&&Kh(t,a);var L=m=r.createElement("link");oe(L),Mn(L,"link",t),L._p=new Promise(function(W,et){L.onload=W,L.onerror=et}),L.addEventListener("load",function(){E.loading|=1}),L.addEventListener("error",function(){E.loading|=2}),E.loading|=4,Nc(m,n,r)}m={type:"stylesheet",instance:m,count:1,state:E},c.set(u,m)}}}function DM(t,n){ha.X(t,n);var a=Us;if(a&&t){var r=li(a).hoistableScripts,c=Ls(t),u=r.get(c);u||(u=a.querySelector(Jo(c)),u||(t=O({src:t,async:!0},n),(n=_i.get(c))&&Qh(t,n),u=a.createElement("script"),oe(u),Mn(u,"link",t),a.head.appendChild(u)),u={type:"script",instance:u,count:1,state:null},r.set(c,u))}}function UM(t,n){ha.M(t,n);var a=Us;if(a&&t){var r=li(a).hoistableScripts,c=Ls(t),u=r.get(c);u||(u=a.querySelector(Jo(c)),u||(t=O({src:t,async:!0,type:"module"},n),(n=_i.get(c))&&Qh(t,n),u=a.createElement("script"),oe(u),Mn(u,"link",t),a.head.appendChild(u)),u={type:"script",instance:u,count:1,state:null},r.set(c,u))}}function z_(t,n,a,r){var c=(c=N.current)?Ko(c):null;if(!c)throw Error(s(446));switch(t){case"meta":case"title":return null;case"style":return typeof a.precedence=="string"&&typeof a.href=="string"?(a=Ns(a.href),n=li(c).hoistableStyles,r=n.get(a),r||(r={type:"style",instance:null,count:0,state:null},n.set(a,r)),r):{type:"void",instance:null,count:0,state:null};case"link":if(a.rel==="stylesheet"&&typeof a.href=="string"&&typeof a.precedence=="string"){t=Ns(a.href);var u=li(c).hoistableStyles,m=u.get(t);if(m||(c=c.ownerDocument||c,m={type:"stylesheet",instance:null,count:0,state:{loading:0,preload:null}},u.set(t,m),(u=c.querySelector(Qo(t)))?u._p||(m.instance=u,m.state.loading=5):(u=_i.get(t),u||(u={rel:"preload",as:"style",href:a.href,crossOrigin:a.crossOrigin,integrity:a.integrity,media:a.media,hrefLang:a.hrefLang,referrerPolicy:a.referrerPolicy},_i.set(t,u)),NM(c,t,u,m.state))),n&&r===null)throw Error(s(528,""));return m}if(n&&r!==null)throw Error(s(529,""));return null;case"script":return n=a.async,a=a.src,typeof a=="string"&&n&&typeof n!="function"&&typeof n!="symbol"?(a=Ls(a),n=li(c).hoistableScripts,r=n.get(a),r||(r={type:"script",instance:null,count:0,state:null},n.set(a,r)),r):{type:"void",instance:null,count:0,state:null};default:throw Error(s(444,t))}}function Ns(t){return'href="'+ci(t)+'"'}function Qo(t){return'link[rel="stylesheet"]['+t+"]"}function I_(t){return O({},t,{"data-precedence":t.precedence,precedence:null})}function NM(t,n,a,r){if(n=t.querySelector('link[rel="preload"][as="style"]['+n+"]")){if(n[Bn]!==!0){r.loading=1;return}}else n=t.createElement("link"),n[Bn]=!0,n.onload=n.onerror=Kn.bind(null,n),Mn(n,"link",a),oe(n),t.head.appendChild(n);r.preload=n,n.addEventListener("load",function(){return r.loading|=1}),n.addEventListener("error",function(){return r.loading|=2})}function Ls(t){return'[src="'+ci(t)+'"]'}function Jo(t){return"script[async]"+t}function B_(t,n,a){if(n.count++,n.instance===null)switch(n.type){case"style":var r=t.querySelector('style[data-href~="'+ci(a.href)+'"]');if(r)return n.instance=r,oe(r),r;var c=O({},a,{"data-href":a.href,"data-precedence":a.precedence,href:null,precedence:null});return r=(t.ownerDocument||t).createElement("style"),oe(r),Mn(r,"style",c),Nc(r,a.precedence,t),n.instance=r;case"stylesheet":c=Ns(a.href);var u=t.querySelector(Qo(c));if(u)return n.state.loading|=4,n.instance=u,oe(u),u;r=I_(a),(c=_i.get(c))&&Kh(r,c),u=(t.ownerDocument||t).createElement("link"),oe(u);var m=u;return m._p=new Promise(function(E,L){m.onload=E,m.onerror=L}),Mn(u,"link",r),n.state.loading|=4,Nc(u,a.precedence,t),n.instance=u;case"script":return u=Ls(a.src),(c=t.querySelector(Jo(u)))?(n.instance=c,oe(c),c):(r=a,(c=_i.get(u))&&(r=O({},a),Qh(r,c)),t=t.ownerDocument||t,c=t.createElement("script"),oe(c),Mn(c,"link",r),t.head.appendChild(c),n.instance=c);case"void":return null;default:throw Error(s(443,n.type))}else n.type==="stylesheet"&&(n.state.loading&4)===0&&(r=n.instance,n.state.loading|=4,Nc(r,a.precedence,t));return n.instance}function Nc(t,n,a){for(var r=a.querySelectorAll('link[rel="stylesheet"][data-precedence],style[data-precedence]'),c=r.length?r[r.length-1]:null,u=c,m=0;m<r.length;m++){var E=r[m];if(E.dataset.precedence===n)u=E;else if(u!==c)break}u?u.parentNode.insertBefore(t,u.nextSibling):(n=a.nodeType===9?a.head:a,n.insertBefore(t,n.firstChild))}function Kh(t,n){t.crossOrigin==null&&(t.crossOrigin=n.crossOrigin),t.referrerPolicy==null&&(t.referrerPolicy=n.referrerPolicy),t.title==null&&(t.title=n.title)}function Qh(t,n){t.crossOrigin==null&&(t.crossOrigin=n.crossOrigin),t.referrerPolicy==null&&(t.referrerPolicy=n.referrerPolicy),t.integrity==null&&(t.integrity=n.integrity)}var Lc=null;function F_(t,n,a){if(Lc===null){var r=new Map,c=Lc=new Map;c.set(a,r)}else c=Lc,r=c.get(a),r||(r=new Map,c.set(a,r));if(r.has(t))return r;for(r.set(t,null),a=a.getElementsByTagName(t),c=0;c<a.length;c++){var u=a[c];if(!(u[Yt]||u[Kt]||t==="link"&&u.getAttribute("rel")==="stylesheet")&&u.namespaceURI!=="http://www.w3.org/2000/svg"){var m=u.getAttribute(n)||"";m=t+m;var E=r.get(m);E?E.push(u):r.set(m,[u])}}return r}function Jh(t,n,a){t=t.ownerDocument||t,t.head.insertBefore(a,n==="title"?t.querySelector("head > title"):null)}function LM(t,n,a){if(a===1||n.itemProp!=null)return!1;switch(t){case"meta":case"title":return!0;case"style":if(typeof n.precedence!="string"||typeof n.href!="string"||n.href==="")break;return!0;case"link":if(typeof n.rel!="string"||typeof n.href!="string"||n.href===""||n.onLoad||n.onError)break;switch(n.rel){case"stylesheet":return t=n.disabled,typeof n.precedence=="string"&&t==null;default:return!0}case"script":if(n.async&&typeof n.async!="function"&&typeof n.async!="symbol"&&!n.onLoad&&!n.onError&&n.src&&typeof n.src=="string")return!0}return!1}function H_(t,n){return t==="img"&&n.src!=null&&n.src!==""&&n.onLoad==null&&n.loading!=="lazy"}function G_(t){return!(t.type==="stylesheet"&&(t.state.loading&3)===0)}function V_(t){return(t.width||100)*(t.height||100)*(typeof devicePixelRatio=="number"?devicePixelRatio:1)*.25}function k_(t,n){typeof n.decode=="function"&&(t.imgCount++,n.complete||(t.imgBytes+=V_(n),t.suspenseyImages.push(n)),t=zM.bind(t),n.decode().then(t,t))}function OM(t,n,a,r){if(a.type==="stylesheet"&&(typeof r.media!="string"||matchMedia(r.media).matches!==!1)&&(a.state.loading&4)===0){if(a.instance===null){var c=Ns(r.href),u=n.querySelector(Qo(c));if(u){n=u._p,n!==null&&typeof n=="object"&&typeof n.then=="function"&&(t.count++,t=$o.bind(t),n.then(t,t)),a.state.loading|=4,a.instance=u,oe(u);return}u=n.ownerDocument||n,r=I_(r),(c=_i.get(c))&&Kh(r,c),u=u.createElement("link"),oe(u);var m=u;m._p=new Promise(function(E,L){m.onload=E,m.onerror=L}),Mn(u,"link",r),a.instance=u}t.stylesheets===null&&(t.stylesheets=new Map),t.stylesheets.set(a,n),(n=a.state.preload)&&(a.state.loading&3)===0&&(t.count++,a=$o.bind(t),n.addEventListener("load",a),n.addEventListener("error",a))}}var Oc=0;function PM(t,n){return t.stylesheets&&t.count===0&&zc(t,t.stylesheets),0<t.count||0<t.imgCount?function(a){var r=setTimeout(function(){if(t.stylesheets&&zc(t,t.stylesheets),t.unsuspend){var u=t.unsuspend;t.unsuspend=null,u()}},6e4+n);0<t.imgBytes&&Oc===0&&(Oc=62500*$y());var c=setTimeout(function(){if(t.waitingForImages=!1,t.count===0&&(t.stylesheets&&zc(t,t.stylesheets),t.unsuspend)){var u=t.unsuspend;t.unsuspend=null,u()}},(t.imgBytes>Oc?50:800)+n);return t.unsuspend=a,function(){t.unsuspend=null,clearTimeout(r),clearTimeout(c)}}:null}function X_(t){if(t.count===0&&(t.imgCount===0||!t.waitingForImages)){if(t.stylesheets)zc(t,t.stylesheets);else if(t.unsuspend){var n=t.unsuspend;t.unsuspend=null,n()}}}function $o(){this.count--,X_(this)}function zM(){this.imgCount--,X_(this)}var Pc=null;function zc(t,n){t.stylesheets=null,t.unsuspend!==null&&(t.count++,Pc=new Map,n.forEach(IM,t),Pc=null,$o.call(t))}function IM(t,n){if(!(n.state.loading&4)){var a=Pc.get(t);if(a)var r=a.get(null);else{a=new Map,Pc.set(t,a);for(var c=t.querySelectorAll("link[data-precedence],style[data-precedence]"),u=0;u<c.length;u++){var m=c[u];(m.nodeName==="LINK"||m.getAttribute("media")!=="not all")&&(a.set(m.dataset.precedence,m),r=m)}r&&a.set(null,r)}c=n.instance,m=c.getAttribute("data-precedence"),u=a.get(m)||r,u===r&&a.set(null,c),a.set(m,c),this.count++,r=$o.bind(this),c.addEventListener("load",r),c.addEventListener("error",r),u?u.parentNode.insertBefore(c,u.nextSibling):(t=t.nodeType===9?t.head:t,t.insertBefore(c,t.firstChild)),n.state.loading|=4}}var Os={$$typeof:st,Provider:null,Consumer:null,_currentValue:pe,_currentValue2:pe,_threadCount:0};function BM(t,n,a,r,c,u,m,E,L){this.tag=1,this.containerInfo=t,this.pingCache=this.current=this.pendingChildren=null,this.timeoutHandle=-1,this.callbackNode=this.next=this.pendingContext=this.context=this.cancelPendingCommit=null,this.callbackPriority=0,this.expirationTimes=po(-1),this.entangledLanes=this.shellSuspendCounter=this.errorRecoveryDisabledLanes=this.expiredLanes=this.warmLanes=this.pingedLanes=this.suspendedLanes=this.pendingLanes=0,this.entanglements=po(0),this.hiddenUpdates=po(null),this.identifierPrefix=r,this.onUncaughtError=c,this.onCaughtError=u,this.onRecoverableError=m,this.pooledCache=null,this.pooledCacheLanes=0,this.formState=L,this.transitionTypes=null,this.incompleteTransitions=new Map}function q_(t,n,a,r,c,u,m,E,L,W,et,dt){return t=new BM(t,n,a,m,L,W,et,dt,E),n=1,u===!0&&(n|=24),u=Fn(3,null,null,n),t.current=u,u.stateNode=t,n=df(),n.refCount++,t.pooledCache=n,n.refCount++,u.memoizedState={element:r,isDehydrated:a,cache:n},_f(u),t}function Y_(t){return t?(t=ss,t):ss}function W_(t,n,a,r,c,u){c=Y_(c),r.context===null?r.context=c:r.pendingContext=c,r=Pa(n),r.payload={element:a},u=u===void 0?null:u,u!==null&&(r.callback=u),a=za(t,r,n),a!==null&&(kn(a,t,n),Do(a,t,n))}function j_(t,n){if(t=t.memoizedState,t!==null&&t.dehydrated!==null){var a=t.retryLane;t.retryLane=a!==0&&a<n?a:n}}function $h(t,n){j_(t,n),(t=t.alternate)&&j_(t,n)}function Z_(t){if(t.tag===13||t.tag===31){var n=vr(t,67108864);n!==null&&kn(n,t,67108864),$h(t,67108864)}}function K_(t){if(t.tag===13||t.tag===31){var n=ii();n=bt(n);var a=vr(t,n);a!==null&&kn(a,t,n),$h(t,n)}}var Ps=!0;function FM(t,n,a,r){var c=Et.T;Et.T=null;var u=At.p;try{At.p=2,td(t,n,a,r)}finally{At.p=u,Et.T=c}}function HM(t,n,a,r){var c=Et.T;Et.T=null;var u=At.p;try{At.p=8,td(t,n,a,r)}finally{At.p=u,Et.T=c}}function td(t,n,a,r){if(Ps){var c=ed(r);if(c===null)Ph(t,n,r,Ic,a),J_(t,r);else if(VM(c,t,n,a,r))r.stopPropagation();else if(J_(t,r),n&4&&-1<GM.indexOf(t)){for(;c!==null;){var u=Zn(c);if(u!==null)switch(u.tag){case 3:if(u=u.stateNode,u.current.memoizedState.isDehydrated){var m=Pi(u.pendingLanes);if(m!==0){var E=u;for(E.pendingLanes|=2,E.entangledLanes|=2;m;){var L=1<<31-bn(m);E.entanglements[1]|=L,m&=~L}Yi(u),(De&6)===0&&(Mc=V()+500,Yo(0))}}break;case 31:case 13:E=vr(u,2),E!==null&&kn(E,u,2),bc(),$h(u,2)}if(u=ed(r),u===null&&Ph(t,n,r,Ic,a),u===c)break;c=u}c!==null&&r.stopPropagation()}else Ph(t,n,r,null,a)}}function ed(t){return t=Fu(t),nd(t)}var Ic=null;function nd(t){if(Ic=null,t=on(t),t!==null){var n=f(t);if(n===null)t=null;else{var a=n.tag;if(a===13){if(t=h(n),t!==null)return t;t=null}else if(a===31){if(t=d(n),t!==null)return t;t=null}else if(a===3){if(n.stateNode.current.memoizedState.isDehydrated)return n.tag===3?n.stateNode.containerInfo:null;t=null}else n!==t&&(t=null)}}return Ic=t,null}function Q_(t){switch(t){case"beforetoggle":case"cancel":case"click":case"close":case"contextmenu":case"copy":case"cut":case"auxclick":case"dblclick":case"dragend":case"dragstart":case"drop":case"focusin":case"focusout":case"input":case"invalid":case"keydown":case"keypress":case"keyup":case"mousedown":case"mouseup":case"paste":case"pause":case"play":case"pointercancel":case"pointerdown":case"pointerup":case"ratechange":case"reset":case"seeked":case"submit":case"toggle":case"touchcancel":case"touchend":case"touchstart":case"volumechange":case"change":case"selectionchange":case"textInput":case"compositionstart":case"compositionend":case"compositionupdate":case"beforeblur":case"afterblur":case"beforeinput":case"blur":case"fullscreenchange":case"fullscreenerror":case"focus":case"hashchange":case"popstate":case"select":case"selectstart":return 2;case"drag":case"dragenter":case"dragexit":case"dragleave":case"dragover":case"mousemove":case"mouseout":case"mouseover":case"pointermove":case"pointerout":case"pointerover":case"resize":case"scroll":case"touchmove":case"wheel":case"mouseenter":case"mouseleave":case"pointerenter":case"pointerleave":return 8;case"message":switch(Ot()){case ft:return 2;case vt:return 8;case Pt:case Ft:return 32;case se:return 268435456;default:return 32}default:return 32}}var id=!1,ja=null,Za=null,Ka=null,tl=new Map,el=new Map,Qa=[],GM="mousedown mouseup touchcancel touchend touchstart auxclick dblclick pointercancel pointerdown pointerup dragend dragstart drop compositionend compositionstart keydown keypress keyup input textInput copy cut paste click change contextmenu reset".split(" ");function J_(t,n){switch(t){case"focusin":case"focusout":ja=null;break;case"dragenter":case"dragleave":Za=null;break;case"mouseover":case"mouseout":Ka=null;break;case"pointerover":case"pointerout":tl.delete(n.pointerId);break;case"gotpointercapture":case"lostpointercapture":el.delete(n.pointerId)}}function nl(t,n,a,r,c,u){return t===null||t.nativeEvent!==u?(t={blockedOn:n,domEventName:a,eventSystemFlags:r,nativeEvent:u,targetContainers:[c]},n!==null&&(n=Zn(n),n!==null&&Z_(n)),t):(t.eventSystemFlags|=r,n=t.targetContainers,c!==null&&n.indexOf(c)===-1&&n.push(c),t)}function VM(t,n,a,r,c){switch(n){case"focusin":return ja=nl(ja,t,n,a,r,c),!0;case"dragenter":return Za=nl(Za,t,n,a,r,c),!0;case"mouseover":return Ka=nl(Ka,t,n,a,r,c),!0;case"pointerover":var u=c.pointerId;return tl.set(u,nl(tl.get(u)||null,t,n,a,r,c)),!0;case"gotpointercapture":return u=c.pointerId,el.set(u,nl(el.get(u)||null,t,n,a,r,c)),!0}return!1}function $_(t){var n=on(t.target);if(n!==null){var a=f(n);if(a!==null){if(n=a.tag,n===13){if(n=h(a),n!==null){t.blockedOn=n,jt(t.priority,function(){K_(a)});return}}else if(n===31){if(n=d(a),n!==null){t.blockedOn=n,jt(t.priority,function(){K_(a)});return}}else if(n===3&&a.stateNode.current.memoizedState.isDehydrated){t.blockedOn=a.tag===3?a.stateNode.containerInfo:null;return}}}t.blockedOn=null}function Bc(t){if(t.blockedOn!==null)return!1;for(var n=t.targetContainers;0<n.length;){var a=ed(t.nativeEvent);if(a===null){a=t.nativeEvent;var r=new a.constructor(a.type,a);Bu=r,a.target.dispatchEvent(r),Bu=null}else return n=Zn(a),n!==null&&Z_(n),t.blockedOn=a,!1;n.shift()}return!0}function tv(t,n,a){Bc(t)&&a.delete(n)}function kM(){id=!1,ja!==null&&Bc(ja)&&(ja=null),Za!==null&&Bc(Za)&&(Za=null),Ka!==null&&Bc(Ka)&&(Ka=null),tl.forEach(tv),el.forEach(tv)}function Fc(t,n){t.blockedOn===n&&(t.blockedOn=null,id||(id=!0,o.unstable_scheduleCallback(o.unstable_NormalPriority,kM)))}var Hc=null;function ev(t){Hc!==t&&(Hc=t,o.unstable_scheduleCallback(o.unstable_NormalPriority,function(){Hc===t&&(Hc=null);for(var n=0;n<t.length;n+=3){var a=t[n],r=t[n+1],c=t[n+2];if(typeof r!="function"){if(nd(r||a)===null)continue;break}var u=Zn(a);u!==null&&(t.splice(n,3),n-=3,Bf(u,{pending:!0,data:c,method:a.method,action:r},r,c))}}))}function zs(t){function n(L){return Fc(L,t)}ja!==null&&Fc(ja,t),Za!==null&&Fc(Za,t),Ka!==null&&Fc(Ka,t),tl.forEach(n),el.forEach(n);for(var a=0;a<Qa.length;a++){var r=Qa[a];r.blockedOn===t&&(r.blockedOn=null)}for(;0<Qa.length&&(a=Qa[0],a.blockedOn===null);)$_(a),a.blockedOn===null&&Qa.shift();if(a=(t.ownerDocument||t).$$reactFormReplay,a!=null)for(r=0;r<a.length;r+=3){var c=a[r],u=a[r+1],m=c[Bt]||null;if(typeof u=="function")m||ev(a);else if(m){var E=null;if(u&&u.hasAttribute("formAction")){if(c=u,m=u[Bt]||null)E=m.formAction;else if(nd(c)!==null)continue}else E=m.action;typeof E=="function"?a[r+1]=E:(a.splice(r,3),r-=3),ev(a)}}}function nv(){function t(u){u.canIntercept&&u.info==="react-transition"&&u.intercept({handler:function(){return new Promise(function(m){return c=m})},focusReset:"manual",scroll:"manual"})}function n(){c!==null&&(c(),c=null),r||setTimeout(a,20)}function a(){if(!r&&!navigation.transition){var u=navigation.currentEntry;u&&u.url!=null&&navigation.navigate(u.url,{state:u.getState(),info:"react-transition",history:"replace"})}}if(typeof navigation=="object"){var r=!1,c=null;return navigation.addEventListener("navigate",t),navigation.addEventListener("navigatesuccess",n),navigation.addEventListener("navigateerror",n),setTimeout(a,100),function(){r=!0,navigation.removeEventListener("navigate",t),navigation.removeEventListener("navigatesuccess",n),navigation.removeEventListener("navigateerror",n),c!==null&&(c(),c=null)}}}function ad(t){this._internalRoot=t}Gc.prototype.render=ad.prototype.render=function(t){var n=this._internalRoot;if(n===null)throw Error(s(409));var a=n.current,r=ii();W_(a,r,t,n,null,null)},Gc.prototype.unmount=ad.prototype.unmount=function(){var t=this._internalRoot;if(t!==null){this._internalRoot=null;var n=t.containerInfo;W_(t.current,2,null,t,null,null),bc(),n[me]=null}};function Gc(t){this._internalRoot=t}Gc.prototype.unstable_scheduleHydration=function(t){if(t){var n=Wt();t={blockedOn:null,target:t,priority:n};for(var a=0;a<Qa.length&&n!==0&&n<Qa[a].priority;a++);Qa.splice(a,0,t),a===0&&$_(t)}};var iv=e.version;if(iv!=="19.3.1")throw Error(s(527,iv,"19.3.1"));At.findDOMNode=function(t){var n=t._reactInternals;if(n===void 0)throw typeof t.render=="function"?Error(s(188)):(t=Object.keys(t).join(","),Error(s(268,t)));return t=_(n),t=t!==null?v(t):null,t=t===null?null:t.stateNode,t};var XM={bundleType:0,version:"19.3.1",rendererPackageName:"react-dom",currentDispatcherRef:Et,reconcilerVersion:"19.3.1"};if(typeof __REACT_DEVTOOLS_GLOBAL_HOOK__<"u"){var Vc=__REACT_DEVTOOLS_GLOBAL_HOOK__;if(!Vc.isDisabled&&Vc.supportsFiber)try{Te=Vc.inject(XM),Xe=Vc}catch{}}return al.createRoot=function(t,n){if(!l(t))throw Error(s(299));var a=!1,r="",c=Yg,u=Wg,m=jg;return n!=null&&(n.unstable_strictMode===!0&&(a=!0),n.identifierPrefix!==void 0&&(r=n.identifierPrefix),n.onUncaughtError!==void 0&&(c=n.onUncaughtError),n.onCaughtError!==void 0&&(u=n.onCaughtError),n.onRecoverableError!==void 0&&(m=n.onRecoverableError)),n=q_(t,1,!1,null,null,a,r,null,c,u,m,nv),t[me]=n.current,Oh(t),new ad(n)},al.hydrateRoot=function(t,n,a){if(!l(t))throw Error(s(299));var r=!1,c="",u=Yg,m=Wg,E=jg,L=null;return a!=null&&(a.unstable_strictMode===!0&&(r=!0),a.identifierPrefix!==void 0&&(c=a.identifierPrefix),a.onUncaughtError!==void 0&&(u=a.onUncaughtError),a.onCaughtError!==void 0&&(m=a.onCaughtError),a.onRecoverableError!==void 0&&(E=a.onRecoverableError),a.formState!==void 0&&(L=a.formState)),n=q_(t,1,!0,n,a??null,r,c,L,u,m,E,nv),n.context=Y_(null),a=n.current,r=ii(),r=bt(r),c=Pa(r),c.callback=null,za(a,c,r),a=r,n.current.lanes=a,R(n,a),Yi(n),t[me]=n.current,Oh(t),new Gc(n)},al.version="19.3.1",al}var dv;function nE(){if(dv)return od.exports;dv=1;function o(){if(!(typeof __REACT_DEVTOOLS_GLOBAL_HOOK__>"u"||typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE!="function"))try{__REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE(o)}catch(e){console.error(e)}}return o(),od.exports=eE(),od.exports}var iE=nE();const aE=wx(iE);/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const rE=o=>o.replace(/([a-z0-9])([A-Z])/g,"$1-$2").toLowerCase(),Dx=(...o)=>o.filter((e,i,s)=>!!e&&e.trim()!==""&&s.indexOf(e)===i).join(" ").trim();/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */var sE={xmlns:"http://www.w3.org/2000/svg",width:24,height:24,viewBox:"0 0 24 24",fill:"none",stroke:"currentColor",strokeWidth:2,strokeLinecap:"round",strokeLinejoin:"round"};/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const oE=Ze.forwardRef(({color:o="currentColor",size:e=24,strokeWidth:i=2,absoluteStrokeWidth:s,className:l="",children:f,iconNode:h,...d},p)=>Ze.createElement("svg",{ref:p,...sE,width:e,height:e,stroke:o,strokeWidth:s?Number(i)*24/Number(e):i,className:Dx("lucide",l),...d},[...h.map(([_,v])=>Ze.createElement(_,v)),...Array.isArray(f)?f:[f]]));/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const Qr=(o,e)=>{const i=Ze.forwardRef(({className:s,...l},f)=>Ze.createElement(oE,{ref:f,iconNode:e,className:Dx(`lucide-${rE(o)}`,s),...l}));return i.displayName=`${o}`,i};/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const lE=Qr("Download",[["path",{d:"M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4",key:"ih7n3h"}],["polyline",{points:"7 10 12 15 17 10",key:"2ggqvy"}],["line",{x1:"12",x2:"12",y1:"15",y2:"3",key:"1vk2je"}]]);/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const cE=Qr("Eye",[["path",{d:"M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0",key:"1nclc0"}],["circle",{cx:"12",cy:"12",r:"3",key:"1v7zrd"}]]);/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const uE=Qr("Layers",[["path",{d:"m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z",key:"8b97xw"}],["path",{d:"m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65",key:"dd6zsq"}],["path",{d:"m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65",key:"ep9fru"}]]);/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const fE=Qr("Pause",[["rect",{x:"14",y:"4",width:"4",height:"16",rx:"1",key:"zuxfzm"}],["rect",{x:"6",y:"4",width:"4",height:"16",rx:"1",key:"1okwgv"}]]);/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const hE=Qr("Play",[["polygon",{points:"6 3 20 12 6 21 6 3",key:"1oa8hb"}]]);/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const dE=Qr("SkipBack",[["polygon",{points:"19 20 9 12 19 4 19 20",key:"o2sva"}],["line",{x1:"5",x2:"5",y1:"19",y2:"5",key:"1ocqjk"}]]);/**
 * @license lucide-react v0.460.0 - ISC
 *
 * This source code is licensed under the ISC license.
 * See the LICENSE file in the root directory of this source tree.
 */const pE=Qr("SkipForward",[["polygon",{points:"5 4 15 12 5 20 5 4",key:"16p6eg"}],["line",{x1:"19",x2:"19",y1:"5",y2:"19",key:"futhcm"}]]),pv=o=>{let e;const i=new Set,s=(_,v)=>{const g=typeof _=="function"?_(e):_;if(!Object.is(g,e)){const S=e;e=v??(typeof g!="object"||g===null)?g:Object.assign({},e,g),i.forEach(M=>M(e,S))}},l=()=>e,d={setState:s,getState:l,getInitialState:()=>p,subscribe:_=>(i.add(_),()=>i.delete(_))},p=e=o(s,l,d);return d},mE=(o=>o?pv(o):pv),gE=o=>o;function _E(o,e=gE){const i=gu.useSyncExternalStore(o.subscribe,gu.useCallback(()=>e(o.getState()),[o,e]),()=>e(o.getInitialState()));return gu.useDebugValue(i),i}const mv=o=>{const e=mE(o),i=s=>_E(e,s);return Object.assign(i,e),i},vE=(o=>o?mv(o):mv),xE="http://127.0.0.1:7878";function SE(o=void 0){return o==="1"||o===1||o===!0}function yE(o=void 0){return(typeof o=="string"&&o.trim().length>0?o.trim():xE).replace(/\/+$/,"")}const fd=SE(),jd=yE(),ME=1095062600,Xc=64;class sr extends Error{constructor(i,s=null){super(i);kc(this,"status");this.name="BackendError",this.status=s}}class hd extends Error{constructor(e){super(e),this.name="BinaryMeshProtocolError"}}function EE(o){return o instanceof Error?o.message:String(o)}function TE(o){if(o.byteLength<Xc)throw new hd(`Mesh packet is ${o.byteLength} bytes; expected at least ${Xc} header bytes.`);const e=new DataView(o),i=e.getUint32(0,!0);if(i!==ME)throw new hd(`Bad mesh packet magic 0x${i.toString(16).padStart(8,"0")}; expected 0x41455448 ("AETH").`);const s={magic:i,version:e.getUint32(4,!0),stepIndex:e.getUint32(8,!0),vertexCount:e.getUint32(12,!0),indexCount:e.getUint32(16,!0),triangleCount:e.getUint32(20,!0),edgePolylineFloatCount:e.getUint32(24,!0),hasGhostMesh:e.getUint32(28,!0)!==0,ghostVertexCount:e.getUint32(32,!0),ghostIndexCount:e.getUint32(36,!0),volumeAfterMm3:e.getFloat64(40,!0),volumeDeltaMm3:e.getFloat64(48,!0)},{vertexCount:l,indexCount:f,triangleCount:h,edgePolylineFloatCount:d}=s,p=s.hasGhostMesh?s.ghostVertexCount:0,_=s.hasGhostMesh?s.ghostIndexCount:0,v=3*l+3*l+l+d,g=f+h,S=3*p+3*p+p,M=Xc+4*(v+g+S+_);if(o.byteLength<M)throw new hd(`Mesh packet is truncated: header declares ${M} bytes but only ${o.byteLength} arrived.`);let b=Xc;const C=F=>{const D=new Float32Array(o,b,F);return b+=F*4,D},y=F=>{const D=new Uint32Array(o,b,F);return b+=F*4,D},x=C(3*l),z=C(3*l),P=C(l),U=y(f),nt=y(h),G=C(d);let O=null;return s.hasGhostMesh&&(O={positions:C(3*p),normals:C(3*p),distToIntersection:C(p),indices:y(_)}),{header:s,positions:x,normals:z,distToIntersection:P,indices:U,triangleFaceIds:nt,edgePolylines:G,ghost:O,trailingBytes:o.byteLength-b}}const gv={stp:"stp",igs:"igs",dxf:"dxf",hlr_dxf:"dxf",hlr_svg:"svg",stl:"stl"};class bE{constructor(e={}){kc(this,"baseUrl");kc(this,"fetchImpl");this.baseUrl=(e.baseUrl??jd).replace(/\/+$/,""),this.fetchImpl=e.fetchImpl??((i,s)=>fetch(i,s))}async request(e,i){const s=`${this.baseUrl}${e}`;let l;try{l=await this.fetchImpl(s,i)}catch(f){throw new sr(`Cannot reach AETHER kernel at ${s}: ${EE(f)}`)}if(!l.ok){let f="";try{f=(await l.text()).slice(0,300)}catch{}throw new sr(`AETHER kernel ${e} failed with HTTP ${l.status}${f?`: ${f}`:""}`,l.status)}return l}async health(){const i=await(await this.request("/api/health",{method:"GET"})).json();if(!i||typeof i.status!="string")throw new sr("/api/health returned an invalid payload (missing 'status').");return{status:i.status,kernel:typeof i.kernel=="string"?i.kernel:"unknown"}}async evaluate(e){const s=await(await this.request("/api/evaluate",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({source_code:e})})).json();if(!s||!Array.isArray(s.snapshots))throw new sr("/api/evaluate returned an invalid payload (missing 'snapshots' array).");return{snapshots:s.snapshots,parameters:Array.isArray(s.parameters)?s.parameters:[],evaluation:s.evaluation}}async fetchSnapshotMesh(e){if(!Number.isInteger(e)||e<0)throw new RangeError(`Snapshot index must be a non-negative integer, got ${e}.`);const i=await this.request(`/api/snapshot/${e}/binary`,{method:"GET"});return TE(await i.arrayBuffer())}async fetchSpatialAnchors(){const i=await(await this.request("/api/anchors",{method:"GET"})).json();if(!i||!Array.isArray(i.anchors))throw new sr("/api/anchors returned an invalid payload (missing 'anchors' array).");return{anchors:i.anchors,count:typeof i.count=="number"?i.count:i.anchors.length}}async createSpatialAnchor(e){const s=await(await this.request("/api/anchors",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(e)})).json(),l=s==null?void 0:s.anchor;if(!l||typeof l.anchor_id!="string")throw new sr("/api/anchors returned an invalid payload (missing 'anchor').");return l}async deleteSpatialAnchor(e){if(e.trim().length===0)throw new RangeError("anchor_id must be a non-empty string.");await this.request(`/api/anchors/${encodeURIComponent(e)}`,{method:"DELETE"})}async exportManufacturing(e,i="AetherPart"){var h,d;if(!(e in gv))throw new RangeError(`Unknown manufacturing export kind '${e}'.`);const s=await this.request(`/api/export/${e}`,{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({part_name:i})}),l=await s.text(),f=((d=(h=s.headers)==null?void 0:h.get)==null?void 0:d.call(h,"content-type"))??"text/plain";return{filename:`${i}_${e}.${gv[e]}`,contentType:f,content:l}}}function zr(o,e){return new bE({baseUrl:o,fetchImpl:e})}const AE={Millimeter:1,Centimeter:10,Meter:1e3,Inch:25.4},RE={Millimeter:"mm",Centimeter:"cm",Meter:"m",Inch:"in",Degree:"°",Radian:"rad",Newton:"N",MegaPascal:"MPa",Dimensionless:""},_v=new Map;function CE(o){const e=String(o);let i=_v.get(e);return i||(i=new Intl.NumberFormat("en-US",{minimumFractionDigits:o,maximumFractionDigits:o}),_v.set(e,i)),i}function Ux(o){return RE[o]??""}function wE(o,e){const i=AE[e];return i===void 0?o:o/i}function lr(o,e=2){if(!Number.isFinite(o))return"—";const i=Math.max(0,Math.min(6,Math.trunc(e)));return CE(i).format(o)}function Nx(o,e="Millimeter",i=2){const s=wE(o,e),l=lr(s,i),f=Ux(e);return f?e==="Degree"||e==="Radian"?`${l}${f}`:`${l} ${f}`:l}function dd(o,e=1){return Nx(o,"Millimeter",e)}function DE(o,e,i=3){const s=typeof o=="number"&&Number.isFinite(o),l=typeof e=="number"&&Number.isFinite(e);if(!s&&!l)return"";if(s&&l){const f=o,h=e;if(f>0&&Math.abs(f+h)<=1e-9)return`±${lr(f,i)}`;const d=`${f<0?"-":"+"}${lr(Math.abs(f),i)}`,p=`${h<0?"-":"+"}${lr(Math.abs(h),i)}`;return`${d} / ${p}`}return s?`+${lr(o,i)} / -0`:`+0 / ${lr(e,i)}`}function UE(o,e=0){return`${lr(o,e)} mm³`}function NE(o,e=0){return Number.isFinite(o)?`${o>0?"+":o<0?"-":""}${lr(Math.abs(o),e)} mm³`:"—"}function pd(o,e,i){return Number.isFinite(o)?Math.max(e,Math.min(i,o)):e}const LE=3;function OE(o,e){return Math.max(o.min,Math.min(o.max,e))}function PE(o,e){return`${o.toFixed(LE)}${Ux(e)}`}function zE(o,e,i){const{start_byte:s,end_byte:l}=e.literal_span;if(!Number.isInteger(s)||!Number.isInteger(l))throw new Error(`Parameter '${e.name}' has a non-integer literal span.`);if(s<0||l>o.length||l<=s)throw new Error(`Parameter '${e.name}' literal span [${s}, ${l}) is outside the source (${o.length} bytes).`);const f=OE(e,i),h=PE(f,e.unit);return o.slice(0,s)+h+o.slice(l)}let IE=null;function qc(){return IE}async function vv(){return null}function BE(){return{sourceCode:"",parameters:[],steps:[],activeStepIndex:0,mockMode:fd,backendStatus:fd?"mock":"offline",mockDataReady:!fd}}function $a(o){return o instanceof Error?o.message:String(o)}function md(o,e){const i=[...o];for(const s of e){const l=i.findIndex(f=>f.anchor_id===s.anchor_id);l>=0?i[l]=s:i.push(s)}return i}const Ir=BE();let rl=0;const Ea=vE((o,e)=>({sourceCode:Ir.sourceCode,parameters:Ir.parameters,steps:Ir.steps,activeStepIndex:Ir.activeStepIndex,growthProgress:1,isPlaying:!1,playbackSpeed:1,showGhostVolumes:!0,showZebraStripes:!1,sectionCutZ:50,hoveredFaceId:null,selectedFaceIds:[],spatialAnchors:[],anchorsSyncError:null,anchorsSyncing:!1,gitDiffMode:!1,vlmReportMessage:null,backendUrl:jd,backendStatus:Ir.backendStatus,sketchMode:!1,mockMode:Ir.mockMode,geometryRevision:0,pendingBackendSync:!1,lastError:null,activeDecodedMesh:null,activeDecodedMeshStepIndex:null,meshLoading:!1,meshLoadError:null,mockDataReady:Ir.mockDataReady,ensureMockDataLoaded:async()=>{const i=e();if(!(!i.mockMode||i.mockDataReady))try{const s=await vv();if(!s)throw new Error("This build has no offline mock provider. Rebuild with VITE_USE_MOCK=1 or connect the live kernel.");const l=s.createMockWorkbenchData();o({sourceCode:l.sourceCode,parameters:l.parameters,steps:l.steps,activeStepIndex:Math.max(0,l.steps.length-1),mockDataReady:!0,backendStatus:"mock",geometryRevision:e().geometryRevision+1,lastError:null,activeDecodedMesh:null,activeDecodedMeshStepIndex:null})}catch(s){o({mockDataReady:!1,backendStatus:"error",lastError:$a(s)})}},setSourceCode:i=>{const s=e();if(s.mockMode){const l=qc();if(!l){o({sourceCode:i,pendingBackendSync:!1});return}const f=l.parseMockParams(i),h=l.buildMockSnapshots(f);o({sourceCode:i,parameters:f,steps:h,activeStepIndex:Math.min(s.activeStepIndex,Math.max(0,h.length-1)),geometryRevision:s.geometryRevision+1,pendingBackendSync:!1});return}o({sourceCode:i,pendingBackendSync:!0}),s.backendStatus==="live"&&e().syncWithBackend(i)},updateParameterValue:(i,s)=>{const l=e(),f=l.parameters.find(p=>p.name===i);if(!f)return;const h=zE(l.sourceCode,f,s),d=pd(s,f.min,f.max);if(l.mockMode){const p=qc();if(!p)return;const _=p.parseMockParams(h),v=p.buildMockSnapshots(_);o({sourceCode:h,parameters:_,steps:v,activeStepIndex:Math.min(l.activeStepIndex,Math.max(0,v.length-1)),geometryRevision:l.geometryRevision+1,pendingBackendSync:!1});return}o({sourceCode:h,parameters:l.parameters.map(p=>p.name===i?{...p,value:d}:p),pendingBackendSync:!0}),e().syncWithBackend(h)},addFeature:i=>{const s=e(),l=s.steps.length,f={...i,step_index:l};o({steps:[...s.steps,f],activeStepIndex:l,geometryRevision:s.geometryRevision+1,activeDecodedMesh:null,activeDecodedMeshStepIndex:null})},updateFeature:(i,s)=>{const l=e();l.steps.some(f=>f.step_index===i)&&o({steps:l.steps.map(f=>f.step_index===i?{...f,...s,step_index:f.step_index}:f),geometryRevision:l.geometryRevision+1,activeDecodedMesh:null,activeDecodedMeshStepIndex:null})},removeFeature:i=>{const s=e(),l=s.steps.filter(f=>f.step_index!==i).map((f,h)=>({...f,step_index:h}));o({steps:l,activeStepIndex:Math.min(s.activeStepIndex,Math.max(0,l.length-1)),geometryRevision:s.geometryRevision+1,activeDecodedMesh:null,activeDecodedMeshStepIndex:null})},setActiveStepIndex:i=>{const s=Math.max(0,e().steps.length-1);o({activeStepIndex:pd(Math.trunc(i),0,s)})},setGrowthProgress:i=>o({growthProgress:pd(i,0,1)}),togglePlayback:()=>o(i=>({isPlaying:!i.isPlaying})),setPlaybackSpeed:i=>o({playbackSpeed:i}),toggleGhostVolumes:()=>o(i=>({showGhostVolumes:!i.showGhostVolumes})),toggleZebraStripes:()=>o(i=>({showZebraStripes:!i.showZebraStripes})),toggleSketchMode:()=>o(i=>({sketchMode:!i.sketchMode})),setBackendUrl:i=>{const s=i.trim().replace(/\/+$/,"")||jd;o({backendUrl:s}),e().mockMode||o({backendStatus:"offline",lastError:null})},connectBackend:async()=>{const i=e();if(i.mockMode)return o({backendStatus:"mock",lastError:null}),!0;o({backendStatus:"syncing",lastError:null});try{const s=await zr(i.backendUrl).health();if(s.status!=="ok")throw new sr(`Kernel reported status '${s.status}'.`);return o({backendStatus:"live"}),!0}catch(s){return o({backendStatus:"error",lastError:$a(s)}),!1}},syncWithBackend:async i=>{const s=e(),l=i??s.sourceCode;if(s.mockMode){const f=qc();if(!f)return;const h=f.parseMockParams(l),d=f.buildMockSnapshots(h);o({parameters:h,steps:d,activeStepIndex:Math.min(s.activeStepIndex,Math.max(0,d.length-1)),backendStatus:"mock",geometryRevision:s.geometryRevision+1,pendingBackendSync:!1,lastError:null});return}if(l.trim().length===0){await e().connectBackend();return}o({backendStatus:"syncing",pendingBackendSync:!0});try{const f=await zr(s.backendUrl).evaluate(l);rl+=1,o(h=>({steps:f.snapshots,parameters:f.parameters,activeStepIndex:Math.min(h.activeStepIndex,Math.max(0,f.snapshots.length-1)),backendStatus:"live",pendingBackendSync:!1,geometryRevision:h.geometryRevision+1,lastError:null,activeDecodedMesh:null,activeDecodedMeshStepIndex:null,meshLoading:!1,meshLoadError:null}))}catch(f){o({backendStatus:"error",pendingBackendSync:!1,lastError:$a(f)})}},loadBinaryMeshForStep:async i=>{const s=e();if(s.mockMode)return;if(!Number.isInteger(i)||i<0){o({activeDecodedMesh:null,activeDecodedMeshStepIndex:null,meshLoading:!1,meshLoadError:`Snapshot index must be a non-negative integer, got ${i}.`});return}rl+=1;const l=rl;o({meshLoading:!0,meshLoadError:null});try{const f=await zr(s.backendUrl).fetchSnapshotMesh(i);if(e().mockMode||l!==rl)return;o({activeDecodedMesh:f,activeDecodedMeshStepIndex:i,meshLoading:!1,meshLoadError:null})}catch(f){if(l!==rl)return;o({activeDecodedMesh:null,activeDecodedMeshStepIndex:null,meshLoading:!1,meshLoadError:$a(f)})}},setSectionCutZ:i=>o({sectionCutZ:i}),setHoveredFaceId:i=>o({hoveredFaceId:i}),toggleSelectedFaceId:i=>o(s=>({selectedFaceIds:s.selectedFaceIds.includes(i)?s.selectedFaceIds.filter(l=>l!==i):[...s.selectedFaceIds,i]})),addSpatialAnchor:async i=>{const s=e();if(s.mockMode){o({spatialAnchors:md(s.spatialAnchors,[i]),anchorsSyncError:null});return}o({anchorsSyncing:!0,anchorsSyncError:null});try{const l=await zr(s.backendUrl).createSpatialAnchor(i);o(f=>({spatialAnchors:md(f.spatialAnchors,[l]),anchorsSyncing:!1,anchorsSyncError:null}))}catch(l){o({anchorsSyncing:!1,anchorsSyncError:$a(l)})}},refreshSpatialAnchors:async()=>{const i=e();if(!i.mockMode){o({anchorsSyncing:!0,anchorsSyncError:null});try{const s=await zr(i.backendUrl).fetchSpatialAnchors();o(l=>({spatialAnchors:md(l.spatialAnchors,s.anchors),anchorsSyncing:!1,anchorsSyncError:null}))}catch(s){o({anchorsSyncing:!1,anchorsSyncError:$a(s)})}}},removeSpatialAnchor:async i=>{const s=e();if(s.mockMode){o(l=>({spatialAnchors:l.spatialAnchors.filter(f=>f.anchor_id!==i),anchorsSyncError:null}));return}o({anchorsSyncing:!0,anchorsSyncError:null});try{await zr(s.backendUrl).deleteSpatialAnchor(i),o(l=>({spatialAnchors:l.spatialAnchors.filter(f=>f.anchor_id!==i),anchorsSyncing:!1,anchorsSyncError:null}))}catch(l){o({anchorsSyncing:!1,anchorsSyncError:$a(l)})}},toggleGitDiffMode:()=>o(i=>({gitDiffMode:!i.gitDiffMode})),triggerVlmAudit:()=>{const i=e();if(!i.mockMode){o({vlmReportMessage:"VLM audit is not exposed by the live kernel (no /api/vlm endpoint). No inspection was produced."});return}const s=qc(),l=i.steps[i.activeStepIndex];o({vlmReportMessage:s?s.createMockVlmReport(l):"The offline mock provider is unavailable in this build; no inspection was produced."})},clearLastError:()=>o({lastError:null}),exportManufacturingFileAsync:async i=>{const s=e();if(s.mockMode){o({lastError:null});const l=await vv();if(!l)throw new sr("This build has no offline mock provider. Rebuild with VITE_USE_MOCK=1 or connect the live kernel to export.");return l.createMockExport(i,s.parameters)}try{const l=await zr(s.backendUrl).exportManufacturing(i,"AetherPart");return o({lastError:null}),{filename:l.filename,content:l.content}}catch(l){throw o({lastError:$a(l)}),l}}})),FE=()=>{const{sourceCode:o,steps:e,activeStepIndex:i,setSourceCode:s}=Ea(),l=e[i],f=(l==null?void 0:l.source_span.start_line)??-1;return _t.jsxs("div",{className:"flex h-full flex-col border-r border-slate-800 bg-slate-950",children:[_t.jsxs("div",{className:"flex items-center justify-between border-b border-slate-800 bg-slate-900 px-3 py-2",children:[_t.jsx("span",{className:"font-mono text-xs font-semibold uppercase tracking-wider text-slate-300",children:"AetherScript AST Editor"}),f>0&&_t.jsxs("span",{className:"rounded bg-cyan-500/20 px-2 py-0.5 font-mono text-[11px] text-cyan-300",children:["Active Line L",f]})]}),_t.jsx("textarea",{value:o,onChange:h=>s(h.target.value),spellCheck:!1,className:"flex-1 resize-none bg-slate-950 p-3 font-mono text-xs leading-6 text-slate-200 focus:outline-none"})]})},HE=()=>{const{parameters:o,updateParameterValue:e}=Ea(),i=Array.from(new Set(o.map(s=>s.group)));return _t.jsxs("div",{className:"flex flex-col gap-3 border-b border-slate-800 p-3",children:[_t.jsxs("div",{className:"flex items-center justify-between",children:[_t.jsx("h2",{className:"font-mono text-xs font-semibold uppercase tracking-wider text-slate-300",children:"@param Auto-UI & PMI Tolerances"}),_t.jsxs("span",{className:"rounded bg-slate-800 px-2 py-0.5 font-mono text-[10px] text-slate-400",children:[o.length," params"]})]}),i.map(s=>_t.jsxs("div",{className:"rounded border border-slate-800 bg-slate-900/70 p-2.5",children:[_t.jsx("div",{className:"mb-2 text-[11px] font-semibold uppercase tracking-wide text-cyan-400",children:s}),_t.jsx("div",{className:"flex flex-col gap-2.5",children:o.filter(l=>l.group===s).map(l=>{const f=DE(l.tolerance_upper,l.tolerance_lower);return _t.jsxs("div",{className:"flex flex-col gap-1",children:[_t.jsxs("div",{className:"flex items-center justify-between text-xs",children:[_t.jsx("span",{className:"font-mono text-slate-200",children:l.label}),_t.jsxs("div",{className:"flex items-center gap-1.5 font-mono",children:[_t.jsx("span",{className:"text-cyan-300",children:Nx(l.value,l.unit)}),f.length>0&&_t.jsx("span",{className:"rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] text-emerald-300",children:f})]})]}),_t.jsx("input",{type:"range","aria-label":`${l.label} parameter`,"data-testid":`param-slider-${l.name}`,min:l.min,max:l.max,step:l.step,value:l.value,onChange:h=>e(l.name,parseFloat(h.target.value)),className:"h-1.5 w-full accent-cyan-400"})]},l.name)})})]},s))]})},GE=()=>{const{steps:o,activeStepIndex:e,growthProgress:i,isPlaying:s,playbackSpeed:l,setActiveStepIndex:f,setGrowthProgress:h,togglePlayback:d,setPlaybackSpeed:p}=Ea();return Ze.useEffect(()=>{if(!s)return;const _=window.setInterval(()=>{const v=Ea.getState();v.growthProgress<1?v.setGrowthProgress(Math.min(1,v.growthProgress+.05*v.playbackSpeed)):v.activeStepIndex+1<v.steps.length?(v.setActiveStepIndex(v.activeStepIndex+1),v.setGrowthProgress(.05)):v.togglePlayback()},40);return()=>window.clearInterval(_)},[s]),_t.jsxs("div",{className:"flex flex-col gap-2 border-t border-slate-800 bg-slate-900/95 px-4 py-2.5",children:[_t.jsxs("div",{className:"flex items-center justify-between gap-4",children:[_t.jsxs("div",{className:"flex items-center gap-2",children:[_t.jsx("button",{onClick:()=>f(e-1),className:"rounded bg-slate-800 p-1.5 text-slate-200 hover:bg-slate-700",title:"Previous Feature",children:_t.jsx(dE,{className:"h-4 w-4"})}),_t.jsxs("button",{onClick:d,className:"flex items-center gap-1 rounded bg-cyan-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-cyan-500",children:[s?_t.jsx(fE,{className:"h-3.5 w-3.5"}):_t.jsx(hE,{className:"h-3.5 w-3.5"}),s?"Pause":"4D Replay"]}),_t.jsx("button",{onClick:()=>f(e+1),className:"rounded bg-slate-800 p-1.5 text-slate-200 hover:bg-slate-700",title:"Next Feature",children:_t.jsx(pE,{className:"h-4 w-4"})}),_t.jsxs("select",{value:l,onChange:_=>p(parseFloat(_.target.value)),className:"rounded border border-slate-700 bg-slate-800 px-2 py-1 text-xs text-slate-200",children:[_t.jsx("option",{value:.5,children:"0.5x"}),_t.jsx("option",{value:1,children:"1.0x"}),_t.jsx("option",{value:2,children:"2.0x"})]})]}),_t.jsxs("div",{className:"flex flex-1 items-center gap-3",children:[_t.jsx("span",{className:"font-mono text-xs text-slate-400",children:"Growth"}),_t.jsx("input",{type:"range",min:.05,max:1,step:.01,value:i,onChange:_=>h(parseFloat(_.target.value)),className:"h-1.5 flex-1 accent-cyan-400"}),_t.jsxs("span",{className:"w-12 text-right font-mono text-xs text-cyan-300",children:[Math.round(i*100),"%"]})]})]}),_t.jsx("div",{className:"flex gap-2 overflow-x-auto pb-1",children:o.map(_=>{const v=_.step_index===e;return _t.jsxs("button",{onClick:()=>f(_.step_index),className:`flex min-w-[180px] flex-col rounded border px-3 py-1.5 text-left transition ${v?"border-cyan-400 bg-cyan-950/50":"border-slate-700/80 bg-slate-800/60 hover:border-slate-600"}`,children:[_t.jsxs("div",{className:"flex items-center justify-between text-xs font-semibold text-slate-100",children:[_t.jsx("span",{className:"truncate",children:_.feature_name}),_t.jsxs("span",{className:"font-mono text-[10px] text-slate-400",children:["L",_.source_span.start_line]})]}),_t.jsxs("div",{className:"mt-0.5 flex items-center justify-between font-mono text-[11px] text-slate-400",children:[_t.jsx("span",{children:_.op_kind}),_t.jsx("span",{className:_.volume_delta_mm3<0?"text-rose-400":"text-emerald-400",children:NE(_.volume_delta_mm3)})]}),_.healing_warning&&_t.jsx("span",{className:"mt-1 inline-block rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-medium text-amber-300",children:"Self-Healed"})]},_.step_index)})})]})},VE=()=>{const{gitDiffMode:o,steps:e,activeStepIndex:i}=Ea();if(!o)return null;const s=e[i];return _t.jsxs("div",{className:"mx-3 mb-3 rounded border border-slate-700 bg-slate-900 p-2.5 text-xs",children:[_t.jsx("div",{className:"font-mono font-semibold text-slate-200",children:"3D Git Volumetric Diff (main ↔ feature/lightweight)"}),_t.jsxs("div",{className:"mt-1.5 flex items-center justify-between font-mono text-[11px]",children:[_t.jsx("span",{className:"text-emerald-400",children:"+ Added Rib: +4,200 mm³"}),_t.jsxs("span",{className:"text-rose-400",children:["- Removed Bore: ",s?Math.abs(s.volume_delta_mm3).toFixed(0):0," mm³"]})]})]})},kE=()=>Ea(e=>e.mockMode)?_t.jsx("span",{"data-testid":"mock-data-badge",title:"Offline mock provider active: geometry, volumes and exports are fabricated placeholders, not kernel results.",className:"rounded border border-amber-500/60 bg-amber-500/20 px-2 py-0.5 font-mono text-[11px] font-bold tracking-wider text-amber-300",children:"MOCK DATA"}):null,XE=()=>{const{spatialAnchors:o,anchorsSyncError:e,anchorsSyncing:i,vlmReportMessage:s,triggerVlmAudit:l,refreshSpatialAnchors:f,removeSpatialAnchor:h,toggleGitDiffMode:d,gitDiffMode:p}=Ea(),[_,v]=Ze.useState("");return _t.jsxs("div",{className:"flex flex-1 flex-col gap-2 p-3",children:[_t.jsxs("div",{className:"flex items-center justify-between",children:[_t.jsx("span",{className:"font-mono text-xs font-semibold uppercase tracking-wider text-slate-300",children:"AI Spatial Co-Pilot"}),_t.jsxs("div",{className:"flex gap-1.5",children:[_t.jsx("button",{onClick:()=>void f(),title:"Reload @SpatialAnchor registrations from the kernel workspace",className:"rounded bg-slate-800 px-2 py-1 text-[11px] font-medium text-slate-300 hover:bg-slate-700",children:i?"Syncing…":"↻ Anchors"}),_t.jsx("button",{onClick:l,className:"rounded bg-indigo-600 px-2 py-1 text-[11px] font-medium text-white hover:bg-indigo-500",children:"4-View VLM Audit"}),_t.jsx("button",{onClick:d,className:`rounded px-2 py-1 text-[11px] font-medium ${p?"bg-emerald-600 text-white":"bg-slate-800 text-slate-300 hover:bg-slate-700"}`,children:"3D Git Diff"})]})]}),e&&_t.jsxs("div",{"data-testid":"anchors-sync-error",className:"rounded border border-rose-500/40 bg-rose-950/40 p-2 font-mono text-[11px] text-rose-200",children:["Anchor sync failed: ",e]}),o.length>0&&_t.jsx("div",{className:"flex flex-wrap gap-1",children:o.map(g=>_t.jsxs("span",{className:"flex items-center gap-1 rounded border border-cyan-500/40 bg-cyan-950/60 px-2 py-0.5 font-mono text-[11px] text-cyan-300 hover:bg-cyan-900/60",children:[_t.jsx("button",{onClick:()=>v(S=>`${S} ${g.anchor_id} [${g.inferred_semantic_selector}]`.trim()),children:g.anchor_id}),_t.jsx("button",{onClick:()=>void h(g.anchor_id),title:`Remove ${g.anchor_id} from the kernel workspace`,className:"text-rose-300 hover:text-rose-200",children:"×"})]},g.anchor_id))}),s&&_t.jsx("div",{className:"rounded border border-indigo-500/40 bg-indigo-950/40 p-2 font-mono text-[11px] text-indigo-200",children:s}),_t.jsx("textarea",{value:_,onChange:g=>v(g.target.value),placeholder:"Click @SpatialAnchor tags or describe parametric modification...",className:"h-24 resize-none rounded border border-slate-700 bg-slate-900 p-2 text-xs text-slate-200 placeholder-slate-500 focus:border-cyan-500 focus:outline-none"})]})};/**
 * @license
 * Copyright 2010-2024 Three.js Authors
 * SPDX-License-Identifier: MIT
 */const Bp="170",qE=0,xv=1,YE=2,Lx=1,WE=2,va=3,hr=0,Yn=1,xa=2,ur=0,Js=1,Sv=2,yv=3,Mv=4,jE=5,qr=100,ZE=101,KE=102,QE=103,JE=104,$E=200,tT=201,eT=202,nT=203,Zd=204,Kd=205,iT=206,aT=207,rT=208,sT=209,oT=210,lT=211,cT=212,uT=213,fT=214,Qd=0,Jd=1,$d=2,eo=3,tp=4,ep=5,np=6,ip=7,Ox=0,hT=1,dT=2,fr=0,pT=1,mT=2,gT=3,_T=4,vT=5,xT=6,ST=7,Px=300,no=301,io=302,ap=303,rp=304,Ru=306,sp=1e3,Wr=1001,op=1002,Oi=1003,yT=1004,Yc=1005,ji=1006,gd=1007,jr=1008,Ta=1009,zx=1010,Ix=1011,pl=1012,Fp=1013,Zr=1014,Sa=1015,ml=1016,Hp=1017,Gp=1018,ao=1020,Bx=35902,Fx=1021,Hx=1022,Ni=1023,Gx=1024,Vx=1025,$s=1026,ro=1027,kx=1028,Vp=1029,Xx=1030,kp=1031,Xp=1033,_u=33776,vu=33777,xu=33778,Su=33779,lp=35840,cp=35841,up=35842,fp=35843,hp=36196,dp=37492,pp=37496,mp=37808,gp=37809,_p=37810,vp=37811,xp=37812,Sp=37813,yp=37814,Mp=37815,Ep=37816,Tp=37817,bp=37818,Ap=37819,Rp=37820,Cp=37821,yu=36492,wp=36494,Dp=36495,qx=36283,Up=36284,Np=36285,Lp=36286,MT=3200,ET=3201,Yx=0,TT=1,cr="",xi="srgb",oo="srgb-linear",Cu="linear",Fe="srgb",Is=7680,Ev=519,bT=512,AT=513,RT=514,Wx=515,CT=516,wT=517,DT=518,UT=519,Tv=35044,bv="300 es",ya=2e3,Eu=2001;class lo{addEventListener(e,i){this._listeners===void 0&&(this._listeners={});const s=this._listeners;s[e]===void 0&&(s[e]=[]),s[e].indexOf(i)===-1&&s[e].push(i)}hasEventListener(e,i){if(this._listeners===void 0)return!1;const s=this._listeners;return s[e]!==void 0&&s[e].indexOf(i)!==-1}removeEventListener(e,i){if(this._listeners===void 0)return;const l=this._listeners[e];if(l!==void 0){const f=l.indexOf(i);f!==-1&&l.splice(f,1)}}dispatchEvent(e){if(this._listeners===void 0)return;const s=this._listeners[e.type];if(s!==void 0){e.target=this;const l=s.slice(0);for(let f=0,h=l.length;f<h;f++)l[f].call(this,e);e.target=null}}}const wn=["00","01","02","03","04","05","06","07","08","09","0a","0b","0c","0d","0e","0f","10","11","12","13","14","15","16","17","18","19","1a","1b","1c","1d","1e","1f","20","21","22","23","24","25","26","27","28","29","2a","2b","2c","2d","2e","2f","30","31","32","33","34","35","36","37","38","39","3a","3b","3c","3d","3e","3f","40","41","42","43","44","45","46","47","48","49","4a","4b","4c","4d","4e","4f","50","51","52","53","54","55","56","57","58","59","5a","5b","5c","5d","5e","5f","60","61","62","63","64","65","66","67","68","69","6a","6b","6c","6d","6e","6f","70","71","72","73","74","75","76","77","78","79","7a","7b","7c","7d","7e","7f","80","81","82","83","84","85","86","87","88","89","8a","8b","8c","8d","8e","8f","90","91","92","93","94","95","96","97","98","99","9a","9b","9c","9d","9e","9f","a0","a1","a2","a3","a4","a5","a6","a7","a8","a9","aa","ab","ac","ad","ae","af","b0","b1","b2","b3","b4","b5","b6","b7","b8","b9","ba","bb","bc","bd","be","bf","c0","c1","c2","c3","c4","c5","c6","c7","c8","c9","ca","cb","cc","cd","ce","cf","d0","d1","d2","d3","d4","d5","d6","d7","d8","d9","da","db","dc","dd","de","df","e0","e1","e2","e3","e4","e5","e6","e7","e8","e9","ea","eb","ec","ed","ee","ef","f0","f1","f2","f3","f4","f5","f6","f7","f8","f9","fa","fb","fc","fd","fe","ff"],_d=Math.PI/180,Op=180/Math.PI;function gl(){const o=Math.random()*4294967295|0,e=Math.random()*4294967295|0,i=Math.random()*4294967295|0,s=Math.random()*4294967295|0;return(wn[o&255]+wn[o>>8&255]+wn[o>>16&255]+wn[o>>24&255]+"-"+wn[e&255]+wn[e>>8&255]+"-"+wn[e>>16&15|64]+wn[e>>24&255]+"-"+wn[i&63|128]+wn[i>>8&255]+"-"+wn[i>>16&255]+wn[i>>24&255]+wn[s&255]+wn[s>>8&255]+wn[s>>16&255]+wn[s>>24&255]).toLowerCase()}function qn(o,e,i){return Math.max(e,Math.min(i,o))}function NT(o,e){return(o%e+e)%e}function vd(o,e,i){return(1-i)*o+i*e}function sl(o,e){switch(e.constructor){case Float32Array:return o;case Uint32Array:return o/4294967295;case Uint16Array:return o/65535;case Uint8Array:return o/255;case Int32Array:return Math.max(o/2147483647,-1);case Int16Array:return Math.max(o/32767,-1);case Int8Array:return Math.max(o/127,-1);default:throw new Error("Invalid component type.")}}function Xn(o,e){switch(e.constructor){case Float32Array:return o;case Uint32Array:return Math.round(o*4294967295);case Uint16Array:return Math.round(o*65535);case Uint8Array:return Math.round(o*255);case Int32Array:return Math.round(o*2147483647);case Int16Array:return Math.round(o*32767);case Int8Array:return Math.round(o*127);default:throw new Error("Invalid component type.")}}class Ue{constructor(e=0,i=0){Ue.prototype.isVector2=!0,this.x=e,this.y=i}get width(){return this.x}set width(e){this.x=e}get height(){return this.y}set height(e){this.y=e}set(e,i){return this.x=e,this.y=i,this}setScalar(e){return this.x=e,this.y=e,this}setX(e){return this.x=e,this}setY(e){return this.y=e,this}setComponent(e,i){switch(e){case 0:this.x=i;break;case 1:this.y=i;break;default:throw new Error("index is out of range: "+e)}return this}getComponent(e){switch(e){case 0:return this.x;case 1:return this.y;default:throw new Error("index is out of range: "+e)}}clone(){return new this.constructor(this.x,this.y)}copy(e){return this.x=e.x,this.y=e.y,this}add(e){return this.x+=e.x,this.y+=e.y,this}addScalar(e){return this.x+=e,this.y+=e,this}addVectors(e,i){return this.x=e.x+i.x,this.y=e.y+i.y,this}addScaledVector(e,i){return this.x+=e.x*i,this.y+=e.y*i,this}sub(e){return this.x-=e.x,this.y-=e.y,this}subScalar(e){return this.x-=e,this.y-=e,this}subVectors(e,i){return this.x=e.x-i.x,this.y=e.y-i.y,this}multiply(e){return this.x*=e.x,this.y*=e.y,this}multiplyScalar(e){return this.x*=e,this.y*=e,this}divide(e){return this.x/=e.x,this.y/=e.y,this}divideScalar(e){return this.multiplyScalar(1/e)}applyMatrix3(e){const i=this.x,s=this.y,l=e.elements;return this.x=l[0]*i+l[3]*s+l[6],this.y=l[1]*i+l[4]*s+l[7],this}min(e){return this.x=Math.min(this.x,e.x),this.y=Math.min(this.y,e.y),this}max(e){return this.x=Math.max(this.x,e.x),this.y=Math.max(this.y,e.y),this}clamp(e,i){return this.x=Math.max(e.x,Math.min(i.x,this.x)),this.y=Math.max(e.y,Math.min(i.y,this.y)),this}clampScalar(e,i){return this.x=Math.max(e,Math.min(i,this.x)),this.y=Math.max(e,Math.min(i,this.y)),this}clampLength(e,i){const s=this.length();return this.divideScalar(s||1).multiplyScalar(Math.max(e,Math.min(i,s)))}floor(){return this.x=Math.floor(this.x),this.y=Math.floor(this.y),this}ceil(){return this.x=Math.ceil(this.x),this.y=Math.ceil(this.y),this}round(){return this.x=Math.round(this.x),this.y=Math.round(this.y),this}roundToZero(){return this.x=Math.trunc(this.x),this.y=Math.trunc(this.y),this}negate(){return this.x=-this.x,this.y=-this.y,this}dot(e){return this.x*e.x+this.y*e.y}cross(e){return this.x*e.y-this.y*e.x}lengthSq(){return this.x*this.x+this.y*this.y}length(){return Math.sqrt(this.x*this.x+this.y*this.y)}manhattanLength(){return Math.abs(this.x)+Math.abs(this.y)}normalize(){return this.divideScalar(this.length()||1)}angle(){return Math.atan2(-this.y,-this.x)+Math.PI}angleTo(e){const i=Math.sqrt(this.lengthSq()*e.lengthSq());if(i===0)return Math.PI/2;const s=this.dot(e)/i;return Math.acos(qn(s,-1,1))}distanceTo(e){return Math.sqrt(this.distanceToSquared(e))}distanceToSquared(e){const i=this.x-e.x,s=this.y-e.y;return i*i+s*s}manhattanDistanceTo(e){return Math.abs(this.x-e.x)+Math.abs(this.y-e.y)}setLength(e){return this.normalize().multiplyScalar(e)}lerp(e,i){return this.x+=(e.x-this.x)*i,this.y+=(e.y-this.y)*i,this}lerpVectors(e,i,s){return this.x=e.x+(i.x-e.x)*s,this.y=e.y+(i.y-e.y)*s,this}equals(e){return e.x===this.x&&e.y===this.y}fromArray(e,i=0){return this.x=e[i],this.y=e[i+1],this}toArray(e=[],i=0){return e[i]=this.x,e[i+1]=this.y,e}fromBufferAttribute(e,i){return this.x=e.getX(i),this.y=e.getY(i),this}rotateAround(e,i){const s=Math.cos(i),l=Math.sin(i),f=this.x-e.x,h=this.y-e.y;return this.x=f*s-h*l+e.x,this.y=f*l+h*s+e.y,this}random(){return this.x=Math.random(),this.y=Math.random(),this}*[Symbol.iterator](){yield this.x,yield this.y}}class fe{constructor(e,i,s,l,f,h,d,p,_){fe.prototype.isMatrix3=!0,this.elements=[1,0,0,0,1,0,0,0,1],e!==void 0&&this.set(e,i,s,l,f,h,d,p,_)}set(e,i,s,l,f,h,d,p,_){const v=this.elements;return v[0]=e,v[1]=l,v[2]=d,v[3]=i,v[4]=f,v[5]=p,v[6]=s,v[7]=h,v[8]=_,this}identity(){return this.set(1,0,0,0,1,0,0,0,1),this}copy(e){const i=this.elements,s=e.elements;return i[0]=s[0],i[1]=s[1],i[2]=s[2],i[3]=s[3],i[4]=s[4],i[5]=s[5],i[6]=s[6],i[7]=s[7],i[8]=s[8],this}extractBasis(e,i,s){return e.setFromMatrix3Column(this,0),i.setFromMatrix3Column(this,1),s.setFromMatrix3Column(this,2),this}setFromMatrix4(e){const i=e.elements;return this.set(i[0],i[4],i[8],i[1],i[5],i[9],i[2],i[6],i[10]),this}multiply(e){return this.multiplyMatrices(this,e)}premultiply(e){return this.multiplyMatrices(e,this)}multiplyMatrices(e,i){const s=e.elements,l=i.elements,f=this.elements,h=s[0],d=s[3],p=s[6],_=s[1],v=s[4],g=s[7],S=s[2],M=s[5],b=s[8],C=l[0],y=l[3],x=l[6],z=l[1],P=l[4],U=l[7],nt=l[2],G=l[5],O=l[8];return f[0]=h*C+d*z+p*nt,f[3]=h*y+d*P+p*G,f[6]=h*x+d*U+p*O,f[1]=_*C+v*z+g*nt,f[4]=_*y+v*P+g*G,f[7]=_*x+v*U+g*O,f[2]=S*C+M*z+b*nt,f[5]=S*y+M*P+b*G,f[8]=S*x+M*U+b*O,this}multiplyScalar(e){const i=this.elements;return i[0]*=e,i[3]*=e,i[6]*=e,i[1]*=e,i[4]*=e,i[7]*=e,i[2]*=e,i[5]*=e,i[8]*=e,this}determinant(){const e=this.elements,i=e[0],s=e[1],l=e[2],f=e[3],h=e[4],d=e[5],p=e[6],_=e[7],v=e[8];return i*h*v-i*d*_-s*f*v+s*d*p+l*f*_-l*h*p}invert(){const e=this.elements,i=e[0],s=e[1],l=e[2],f=e[3],h=e[4],d=e[5],p=e[6],_=e[7],v=e[8],g=v*h-d*_,S=d*p-v*f,M=_*f-h*p,b=i*g+s*S+l*M;if(b===0)return this.set(0,0,0,0,0,0,0,0,0);const C=1/b;return e[0]=g*C,e[1]=(l*_-v*s)*C,e[2]=(d*s-l*h)*C,e[3]=S*C,e[4]=(v*i-l*p)*C,e[5]=(l*f-d*i)*C,e[6]=M*C,e[7]=(s*p-_*i)*C,e[8]=(h*i-s*f)*C,this}transpose(){let e;const i=this.elements;return e=i[1],i[1]=i[3],i[3]=e,e=i[2],i[2]=i[6],i[6]=e,e=i[5],i[5]=i[7],i[7]=e,this}getNormalMatrix(e){return this.setFromMatrix4(e).invert().transpose()}transposeIntoArray(e){const i=this.elements;return e[0]=i[0],e[1]=i[3],e[2]=i[6],e[3]=i[1],e[4]=i[4],e[5]=i[7],e[6]=i[2],e[7]=i[5],e[8]=i[8],this}setUvTransform(e,i,s,l,f,h,d){const p=Math.cos(f),_=Math.sin(f);return this.set(s*p,s*_,-s*(p*h+_*d)+h+e,-l*_,l*p,-l*(-_*h+p*d)+d+i,0,0,1),this}scale(e,i){return this.premultiply(xd.makeScale(e,i)),this}rotate(e){return this.premultiply(xd.makeRotation(-e)),this}translate(e,i){return this.premultiply(xd.makeTranslation(e,i)),this}makeTranslation(e,i){return e.isVector2?this.set(1,0,e.x,0,1,e.y,0,0,1):this.set(1,0,e,0,1,i,0,0,1),this}makeRotation(e){const i=Math.cos(e),s=Math.sin(e);return this.set(i,-s,0,s,i,0,0,0,1),this}makeScale(e,i){return this.set(e,0,0,0,i,0,0,0,1),this}equals(e){const i=this.elements,s=e.elements;for(let l=0;l<9;l++)if(i[l]!==s[l])return!1;return!0}fromArray(e,i=0){for(let s=0;s<9;s++)this.elements[s]=e[s+i];return this}toArray(e=[],i=0){const s=this.elements;return e[i]=s[0],e[i+1]=s[1],e[i+2]=s[2],e[i+3]=s[3],e[i+4]=s[4],e[i+5]=s[5],e[i+6]=s[6],e[i+7]=s[7],e[i+8]=s[8],e}clone(){return new this.constructor().fromArray(this.elements)}}const xd=new fe;function jx(o){for(let e=o.length-1;e>=0;--e)if(o[e]>=65535)return!0;return!1}function Tu(o){return document.createElementNS("http://www.w3.org/1999/xhtml",o)}function LT(){const o=Tu("canvas");return o.style.display="block",o}const Av={};function hl(o){o in Av||(Av[o]=!0,console.warn(o))}function OT(o,e,i){return new Promise(function(s,l){function f(){switch(o.clientWaitSync(e,o.SYNC_FLUSH_COMMANDS_BIT,0)){case o.WAIT_FAILED:l();break;case o.TIMEOUT_EXPIRED:setTimeout(f,i);break;default:s()}}setTimeout(f,i)})}function PT(o){const e=o.elements;e[2]=.5*e[2]+.5*e[3],e[6]=.5*e[6]+.5*e[7],e[10]=.5*e[10]+.5*e[11],e[14]=.5*e[14]+.5*e[15]}function zT(o){const e=o.elements;e[11]===-1?(e[10]=-e[10]-1,e[14]=-e[14]):(e[10]=-e[10],e[14]=-e[14]+1)}const Ce={enabled:!0,workingColorSpace:oo,spaces:{},convert:function(o,e,i){return this.enabled===!1||e===i||!e||!i||(this.spaces[e].transfer===Fe&&(o.r=Ma(o.r),o.g=Ma(o.g),o.b=Ma(o.b)),this.spaces[e].primaries!==this.spaces[i].primaries&&(o.applyMatrix3(this.spaces[e].toXYZ),o.applyMatrix3(this.spaces[i].fromXYZ)),this.spaces[i].transfer===Fe&&(o.r=to(o.r),o.g=to(o.g),o.b=to(o.b))),o},fromWorkingColorSpace:function(o,e){return this.convert(o,this.workingColorSpace,e)},toWorkingColorSpace:function(o,e){return this.convert(o,e,this.workingColorSpace)},getPrimaries:function(o){return this.spaces[o].primaries},getTransfer:function(o){return o===cr?Cu:this.spaces[o].transfer},getLuminanceCoefficients:function(o,e=this.workingColorSpace){return o.fromArray(this.spaces[e].luminanceCoefficients)},define:function(o){Object.assign(this.spaces,o)},_getMatrix:function(o,e,i){return o.copy(this.spaces[e].toXYZ).multiply(this.spaces[i].fromXYZ)},_getDrawingBufferColorSpace:function(o){return this.spaces[o].outputColorSpaceConfig.drawingBufferColorSpace},_getUnpackColorSpace:function(o=this.workingColorSpace){return this.spaces[o].workingColorSpaceConfig.unpackColorSpace}};function Ma(o){return o<.04045?o*.0773993808:Math.pow(o*.9478672986+.0521327014,2.4)}function to(o){return o<.0031308?o*12.92:1.055*Math.pow(o,.41666)-.055}const Rv=[.64,.33,.3,.6,.15,.06],Cv=[.2126,.7152,.0722],wv=[.3127,.329],Dv=new fe().set(.4123908,.3575843,.1804808,.212639,.7151687,.0721923,.0193308,.1191948,.9505322),Uv=new fe().set(3.2409699,-1.5373832,-.4986108,-.9692436,1.8759675,.0415551,.0556301,-.203977,1.0569715);Ce.define({[oo]:{primaries:Rv,whitePoint:wv,transfer:Cu,toXYZ:Dv,fromXYZ:Uv,luminanceCoefficients:Cv,workingColorSpaceConfig:{unpackColorSpace:xi},outputColorSpaceConfig:{drawingBufferColorSpace:xi}},[xi]:{primaries:Rv,whitePoint:wv,transfer:Fe,toXYZ:Dv,fromXYZ:Uv,luminanceCoefficients:Cv,outputColorSpaceConfig:{drawingBufferColorSpace:xi}}});let Bs;class IT{static getDataURL(e){if(/^data:/i.test(e.src)||typeof HTMLCanvasElement>"u")return e.src;let i;if(e instanceof HTMLCanvasElement)i=e;else{Bs===void 0&&(Bs=Tu("canvas")),Bs.width=e.width,Bs.height=e.height;const s=Bs.getContext("2d");e instanceof ImageData?s.putImageData(e,0,0):s.drawImage(e,0,0,e.width,e.height),i=Bs}return i.width>2048||i.height>2048?(console.warn("THREE.ImageUtils.getDataURL: Image converted to jpg for performance reasons",e),i.toDataURL("image/jpeg",.6)):i.toDataURL("image/png")}static sRGBToLinear(e){if(typeof HTMLImageElement<"u"&&e instanceof HTMLImageElement||typeof HTMLCanvasElement<"u"&&e instanceof HTMLCanvasElement||typeof ImageBitmap<"u"&&e instanceof ImageBitmap){const i=Tu("canvas");i.width=e.width,i.height=e.height;const s=i.getContext("2d");s.drawImage(e,0,0,e.width,e.height);const l=s.getImageData(0,0,e.width,e.height),f=l.data;for(let h=0;h<f.length;h++)f[h]=Ma(f[h]/255)*255;return s.putImageData(l,0,0),i}else if(e.data){const i=e.data.slice(0);for(let s=0;s<i.length;s++)i instanceof Uint8Array||i instanceof Uint8ClampedArray?i[s]=Math.floor(Ma(i[s]/255)*255):i[s]=Ma(i[s]);return{data:i,width:e.width,height:e.height}}else return console.warn("THREE.ImageUtils.sRGBToLinear(): Unsupported image type. No color space conversion applied."),e}}let BT=0;class Zx{constructor(e=null){this.isSource=!0,Object.defineProperty(this,"id",{value:BT++}),this.uuid=gl(),this.data=e,this.dataReady=!0,this.version=0}set needsUpdate(e){e===!0&&this.version++}toJSON(e){const i=e===void 0||typeof e=="string";if(!i&&e.images[this.uuid]!==void 0)return e.images[this.uuid];const s={uuid:this.uuid,url:""},l=this.data;if(l!==null){let f;if(Array.isArray(l)){f=[];for(let h=0,d=l.length;h<d;h++)l[h].isDataTexture?f.push(Sd(l[h].image)):f.push(Sd(l[h]))}else f=Sd(l);s.url=f}return i||(e.images[this.uuid]=s),s}}function Sd(o){return typeof HTMLImageElement<"u"&&o instanceof HTMLImageElement||typeof HTMLCanvasElement<"u"&&o instanceof HTMLCanvasElement||typeof ImageBitmap<"u"&&o instanceof ImageBitmap?IT.getDataURL(o):o.data?{data:Array.from(o.data),width:o.width,height:o.height,type:o.data.constructor.name}:(console.warn("THREE.Texture: Unable to serialize Texture."),{})}let FT=0;class Wn extends lo{constructor(e=Wn.DEFAULT_IMAGE,i=Wn.DEFAULT_MAPPING,s=Wr,l=Wr,f=ji,h=jr,d=Ni,p=Ta,_=Wn.DEFAULT_ANISOTROPY,v=cr){super(),this.isTexture=!0,Object.defineProperty(this,"id",{value:FT++}),this.uuid=gl(),this.name="",this.source=new Zx(e),this.mipmaps=[],this.mapping=i,this.channel=0,this.wrapS=s,this.wrapT=l,this.magFilter=f,this.minFilter=h,this.anisotropy=_,this.format=d,this.internalFormat=null,this.type=p,this.offset=new Ue(0,0),this.repeat=new Ue(1,1),this.center=new Ue(0,0),this.rotation=0,this.matrixAutoUpdate=!0,this.matrix=new fe,this.generateMipmaps=!0,this.premultiplyAlpha=!1,this.flipY=!0,this.unpackAlignment=4,this.colorSpace=v,this.userData={},this.version=0,this.onUpdate=null,this.isRenderTargetTexture=!1,this.pmremVersion=0}get image(){return this.source.data}set image(e=null){this.source.data=e}updateMatrix(){this.matrix.setUvTransform(this.offset.x,this.offset.y,this.repeat.x,this.repeat.y,this.rotation,this.center.x,this.center.y)}clone(){return new this.constructor().copy(this)}copy(e){return this.name=e.name,this.source=e.source,this.mipmaps=e.mipmaps.slice(0),this.mapping=e.mapping,this.channel=e.channel,this.wrapS=e.wrapS,this.wrapT=e.wrapT,this.magFilter=e.magFilter,this.minFilter=e.minFilter,this.anisotropy=e.anisotropy,this.format=e.format,this.internalFormat=e.internalFormat,this.type=e.type,this.offset.copy(e.offset),this.repeat.copy(e.repeat),this.center.copy(e.center),this.rotation=e.rotation,this.matrixAutoUpdate=e.matrixAutoUpdate,this.matrix.copy(e.matrix),this.generateMipmaps=e.generateMipmaps,this.premultiplyAlpha=e.premultiplyAlpha,this.flipY=e.flipY,this.unpackAlignment=e.unpackAlignment,this.colorSpace=e.colorSpace,this.userData=JSON.parse(JSON.stringify(e.userData)),this.needsUpdate=!0,this}toJSON(e){const i=e===void 0||typeof e=="string";if(!i&&e.textures[this.uuid]!==void 0)return e.textures[this.uuid];const s={metadata:{version:4.6,type:"Texture",generator:"Texture.toJSON"},uuid:this.uuid,name:this.name,image:this.source.toJSON(e).uuid,mapping:this.mapping,channel:this.channel,repeat:[this.repeat.x,this.repeat.y],offset:[this.offset.x,this.offset.y],center:[this.center.x,this.center.y],rotation:this.rotation,wrap:[this.wrapS,this.wrapT],format:this.format,internalFormat:this.internalFormat,type:this.type,colorSpace:this.colorSpace,minFilter:this.minFilter,magFilter:this.magFilter,anisotropy:this.anisotropy,flipY:this.flipY,generateMipmaps:this.generateMipmaps,premultiplyAlpha:this.premultiplyAlpha,unpackAlignment:this.unpackAlignment};return Object.keys(this.userData).length>0&&(s.userData=this.userData),i||(e.textures[this.uuid]=s),s}dispose(){this.dispatchEvent({type:"dispose"})}transformUv(e){if(this.mapping!==Px)return e;if(e.applyMatrix3(this.matrix),e.x<0||e.x>1)switch(this.wrapS){case sp:e.x=e.x-Math.floor(e.x);break;case Wr:e.x=e.x<0?0:1;break;case op:Math.abs(Math.floor(e.x)%2)===1?e.x=Math.ceil(e.x)-e.x:e.x=e.x-Math.floor(e.x);break}if(e.y<0||e.y>1)switch(this.wrapT){case sp:e.y=e.y-Math.floor(e.y);break;case Wr:e.y=e.y<0?0:1;break;case op:Math.abs(Math.floor(e.y)%2)===1?e.y=Math.ceil(e.y)-e.y:e.y=e.y-Math.floor(e.y);break}return this.flipY&&(e.y=1-e.y),e}set needsUpdate(e){e===!0&&(this.version++,this.source.needsUpdate=!0)}set needsPMREMUpdate(e){e===!0&&this.pmremVersion++}}Wn.DEFAULT_IMAGE=null;Wn.DEFAULT_MAPPING=Px;Wn.DEFAULT_ANISOTROPY=1;class Je{constructor(e=0,i=0,s=0,l=1){Je.prototype.isVector4=!0,this.x=e,this.y=i,this.z=s,this.w=l}get width(){return this.z}set width(e){this.z=e}get height(){return this.w}set height(e){this.w=e}set(e,i,s,l){return this.x=e,this.y=i,this.z=s,this.w=l,this}setScalar(e){return this.x=e,this.y=e,this.z=e,this.w=e,this}setX(e){return this.x=e,this}setY(e){return this.y=e,this}setZ(e){return this.z=e,this}setW(e){return this.w=e,this}setComponent(e,i){switch(e){case 0:this.x=i;break;case 1:this.y=i;break;case 2:this.z=i;break;case 3:this.w=i;break;default:throw new Error("index is out of range: "+e)}return this}getComponent(e){switch(e){case 0:return this.x;case 1:return this.y;case 2:return this.z;case 3:return this.w;default:throw new Error("index is out of range: "+e)}}clone(){return new this.constructor(this.x,this.y,this.z,this.w)}copy(e){return this.x=e.x,this.y=e.y,this.z=e.z,this.w=e.w!==void 0?e.w:1,this}add(e){return this.x+=e.x,this.y+=e.y,this.z+=e.z,this.w+=e.w,this}addScalar(e){return this.x+=e,this.y+=e,this.z+=e,this.w+=e,this}addVectors(e,i){return this.x=e.x+i.x,this.y=e.y+i.y,this.z=e.z+i.z,this.w=e.w+i.w,this}addScaledVector(e,i){return this.x+=e.x*i,this.y+=e.y*i,this.z+=e.z*i,this.w+=e.w*i,this}sub(e){return this.x-=e.x,this.y-=e.y,this.z-=e.z,this.w-=e.w,this}subScalar(e){return this.x-=e,this.y-=e,this.z-=e,this.w-=e,this}subVectors(e,i){return this.x=e.x-i.x,this.y=e.y-i.y,this.z=e.z-i.z,this.w=e.w-i.w,this}multiply(e){return this.x*=e.x,this.y*=e.y,this.z*=e.z,this.w*=e.w,this}multiplyScalar(e){return this.x*=e,this.y*=e,this.z*=e,this.w*=e,this}applyMatrix4(e){const i=this.x,s=this.y,l=this.z,f=this.w,h=e.elements;return this.x=h[0]*i+h[4]*s+h[8]*l+h[12]*f,this.y=h[1]*i+h[5]*s+h[9]*l+h[13]*f,this.z=h[2]*i+h[6]*s+h[10]*l+h[14]*f,this.w=h[3]*i+h[7]*s+h[11]*l+h[15]*f,this}divide(e){return this.x/=e.x,this.y/=e.y,this.z/=e.z,this.w/=e.w,this}divideScalar(e){return this.multiplyScalar(1/e)}setAxisAngleFromQuaternion(e){this.w=2*Math.acos(e.w);const i=Math.sqrt(1-e.w*e.w);return i<1e-4?(this.x=1,this.y=0,this.z=0):(this.x=e.x/i,this.y=e.y/i,this.z=e.z/i),this}setAxisAngleFromRotationMatrix(e){let i,s,l,f;const p=e.elements,_=p[0],v=p[4],g=p[8],S=p[1],M=p[5],b=p[9],C=p[2],y=p[6],x=p[10];if(Math.abs(v-S)<.01&&Math.abs(g-C)<.01&&Math.abs(b-y)<.01){if(Math.abs(v+S)<.1&&Math.abs(g+C)<.1&&Math.abs(b+y)<.1&&Math.abs(_+M+x-3)<.1)return this.set(1,0,0,0),this;i=Math.PI;const P=(_+1)/2,U=(M+1)/2,nt=(x+1)/2,G=(v+S)/4,O=(g+C)/4,F=(b+y)/4;return P>U&&P>nt?P<.01?(s=0,l=.707106781,f=.707106781):(s=Math.sqrt(P),l=G/s,f=O/s):U>nt?U<.01?(s=.707106781,l=0,f=.707106781):(l=Math.sqrt(U),s=G/l,f=F/l):nt<.01?(s=.707106781,l=.707106781,f=0):(f=Math.sqrt(nt),s=O/f,l=F/f),this.set(s,l,f,i),this}let z=Math.sqrt((y-b)*(y-b)+(g-C)*(g-C)+(S-v)*(S-v));return Math.abs(z)<.001&&(z=1),this.x=(y-b)/z,this.y=(g-C)/z,this.z=(S-v)/z,this.w=Math.acos((_+M+x-1)/2),this}setFromMatrixPosition(e){const i=e.elements;return this.x=i[12],this.y=i[13],this.z=i[14],this.w=i[15],this}min(e){return this.x=Math.min(this.x,e.x),this.y=Math.min(this.y,e.y),this.z=Math.min(this.z,e.z),this.w=Math.min(this.w,e.w),this}max(e){return this.x=Math.max(this.x,e.x),this.y=Math.max(this.y,e.y),this.z=Math.max(this.z,e.z),this.w=Math.max(this.w,e.w),this}clamp(e,i){return this.x=Math.max(e.x,Math.min(i.x,this.x)),this.y=Math.max(e.y,Math.min(i.y,this.y)),this.z=Math.max(e.z,Math.min(i.z,this.z)),this.w=Math.max(e.w,Math.min(i.w,this.w)),this}clampScalar(e,i){return this.x=Math.max(e,Math.min(i,this.x)),this.y=Math.max(e,Math.min(i,this.y)),this.z=Math.max(e,Math.min(i,this.z)),this.w=Math.max(e,Math.min(i,this.w)),this}clampLength(e,i){const s=this.length();return this.divideScalar(s||1).multiplyScalar(Math.max(e,Math.min(i,s)))}floor(){return this.x=Math.floor(this.x),this.y=Math.floor(this.y),this.z=Math.floor(this.z),this.w=Math.floor(this.w),this}ceil(){return this.x=Math.ceil(this.x),this.y=Math.ceil(this.y),this.z=Math.ceil(this.z),this.w=Math.ceil(this.w),this}round(){return this.x=Math.round(this.x),this.y=Math.round(this.y),this.z=Math.round(this.z),this.w=Math.round(this.w),this}roundToZero(){return this.x=Math.trunc(this.x),this.y=Math.trunc(this.y),this.z=Math.trunc(this.z),this.w=Math.trunc(this.w),this}negate(){return this.x=-this.x,this.y=-this.y,this.z=-this.z,this.w=-this.w,this}dot(e){return this.x*e.x+this.y*e.y+this.z*e.z+this.w*e.w}lengthSq(){return this.x*this.x+this.y*this.y+this.z*this.z+this.w*this.w}length(){return Math.sqrt(this.x*this.x+this.y*this.y+this.z*this.z+this.w*this.w)}manhattanLength(){return Math.abs(this.x)+Math.abs(this.y)+Math.abs(this.z)+Math.abs(this.w)}normalize(){return this.divideScalar(this.length()||1)}setLength(e){return this.normalize().multiplyScalar(e)}lerp(e,i){return this.x+=(e.x-this.x)*i,this.y+=(e.y-this.y)*i,this.z+=(e.z-this.z)*i,this.w+=(e.w-this.w)*i,this}lerpVectors(e,i,s){return this.x=e.x+(i.x-e.x)*s,this.y=e.y+(i.y-e.y)*s,this.z=e.z+(i.z-e.z)*s,this.w=e.w+(i.w-e.w)*s,this}equals(e){return e.x===this.x&&e.y===this.y&&e.z===this.z&&e.w===this.w}fromArray(e,i=0){return this.x=e[i],this.y=e[i+1],this.z=e[i+2],this.w=e[i+3],this}toArray(e=[],i=0){return e[i]=this.x,e[i+1]=this.y,e[i+2]=this.z,e[i+3]=this.w,e}fromBufferAttribute(e,i){return this.x=e.getX(i),this.y=e.getY(i),this.z=e.getZ(i),this.w=e.getW(i),this}random(){return this.x=Math.random(),this.y=Math.random(),this.z=Math.random(),this.w=Math.random(),this}*[Symbol.iterator](){yield this.x,yield this.y,yield this.z,yield this.w}}class HT extends lo{constructor(e=1,i=1,s={}){super(),this.isRenderTarget=!0,this.width=e,this.height=i,this.depth=1,this.scissor=new Je(0,0,e,i),this.scissorTest=!1,this.viewport=new Je(0,0,e,i);const l={width:e,height:i,depth:1};s=Object.assign({generateMipmaps:!1,internalFormat:null,minFilter:ji,depthBuffer:!0,stencilBuffer:!1,resolveDepthBuffer:!0,resolveStencilBuffer:!0,depthTexture:null,samples:0,count:1},s);const f=new Wn(l,s.mapping,s.wrapS,s.wrapT,s.magFilter,s.minFilter,s.format,s.type,s.anisotropy,s.colorSpace);f.flipY=!1,f.generateMipmaps=s.generateMipmaps,f.internalFormat=s.internalFormat,this.textures=[];const h=s.count;for(let d=0;d<h;d++)this.textures[d]=f.clone(),this.textures[d].isRenderTargetTexture=!0;this.depthBuffer=s.depthBuffer,this.stencilBuffer=s.stencilBuffer,this.resolveDepthBuffer=s.resolveDepthBuffer,this.resolveStencilBuffer=s.resolveStencilBuffer,this.depthTexture=s.depthTexture,this.samples=s.samples}get texture(){return this.textures[0]}set texture(e){this.textures[0]=e}setSize(e,i,s=1){if(this.width!==e||this.height!==i||this.depth!==s){this.width=e,this.height=i,this.depth=s;for(let l=0,f=this.textures.length;l<f;l++)this.textures[l].image.width=e,this.textures[l].image.height=i,this.textures[l].image.depth=s;this.dispose()}this.viewport.set(0,0,e,i),this.scissor.set(0,0,e,i)}clone(){return new this.constructor().copy(this)}copy(e){this.width=e.width,this.height=e.height,this.depth=e.depth,this.scissor.copy(e.scissor),this.scissorTest=e.scissorTest,this.viewport.copy(e.viewport),this.textures.length=0;for(let s=0,l=e.textures.length;s<l;s++)this.textures[s]=e.textures[s].clone(),this.textures[s].isRenderTargetTexture=!0;const i=Object.assign({},e.texture.image);return this.texture.source=new Zx(i),this.depthBuffer=e.depthBuffer,this.stencilBuffer=e.stencilBuffer,this.resolveDepthBuffer=e.resolveDepthBuffer,this.resolveStencilBuffer=e.resolveStencilBuffer,e.depthTexture!==null&&(this.depthTexture=e.depthTexture.clone()),this.samples=e.samples,this}dispose(){this.dispatchEvent({type:"dispose"})}}class Kr extends HT{constructor(e=1,i=1,s={}){super(e,i,s),this.isWebGLRenderTarget=!0}}class Kx extends Wn{constructor(e=null,i=1,s=1,l=1){super(null),this.isDataArrayTexture=!0,this.image={data:e,width:i,height:s,depth:l},this.magFilter=Oi,this.minFilter=Oi,this.wrapR=Wr,this.generateMipmaps=!1,this.flipY=!1,this.unpackAlignment=1,this.layerUpdates=new Set}addLayerUpdate(e){this.layerUpdates.add(e)}clearLayerUpdates(){this.layerUpdates.clear()}}class GT extends Wn{constructor(e=null,i=1,s=1,l=1){super(null),this.isData3DTexture=!0,this.image={data:e,width:i,height:s,depth:l},this.magFilter=Oi,this.minFilter=Oi,this.wrapR=Wr,this.generateMipmaps=!1,this.flipY=!1,this.unpackAlignment=1}}class _l{constructor(e=0,i=0,s=0,l=1){this.isQuaternion=!0,this._x=e,this._y=i,this._z=s,this._w=l}static slerpFlat(e,i,s,l,f,h,d){let p=s[l+0],_=s[l+1],v=s[l+2],g=s[l+3];const S=f[h+0],M=f[h+1],b=f[h+2],C=f[h+3];if(d===0){e[i+0]=p,e[i+1]=_,e[i+2]=v,e[i+3]=g;return}if(d===1){e[i+0]=S,e[i+1]=M,e[i+2]=b,e[i+3]=C;return}if(g!==C||p!==S||_!==M||v!==b){let y=1-d;const x=p*S+_*M+v*b+g*C,z=x>=0?1:-1,P=1-x*x;if(P>Number.EPSILON){const nt=Math.sqrt(P),G=Math.atan2(nt,x*z);y=Math.sin(y*G)/nt,d=Math.sin(d*G)/nt}const U=d*z;if(p=p*y+S*U,_=_*y+M*U,v=v*y+b*U,g=g*y+C*U,y===1-d){const nt=1/Math.sqrt(p*p+_*_+v*v+g*g);p*=nt,_*=nt,v*=nt,g*=nt}}e[i]=p,e[i+1]=_,e[i+2]=v,e[i+3]=g}static multiplyQuaternionsFlat(e,i,s,l,f,h){const d=s[l],p=s[l+1],_=s[l+2],v=s[l+3],g=f[h],S=f[h+1],M=f[h+2],b=f[h+3];return e[i]=d*b+v*g+p*M-_*S,e[i+1]=p*b+v*S+_*g-d*M,e[i+2]=_*b+v*M+d*S-p*g,e[i+3]=v*b-d*g-p*S-_*M,e}get x(){return this._x}set x(e){this._x=e,this._onChangeCallback()}get y(){return this._y}set y(e){this._y=e,this._onChangeCallback()}get z(){return this._z}set z(e){this._z=e,this._onChangeCallback()}get w(){return this._w}set w(e){this._w=e,this._onChangeCallback()}set(e,i,s,l){return this._x=e,this._y=i,this._z=s,this._w=l,this._onChangeCallback(),this}clone(){return new this.constructor(this._x,this._y,this._z,this._w)}copy(e){return this._x=e.x,this._y=e.y,this._z=e.z,this._w=e.w,this._onChangeCallback(),this}setFromEuler(e,i=!0){const s=e._x,l=e._y,f=e._z,h=e._order,d=Math.cos,p=Math.sin,_=d(s/2),v=d(l/2),g=d(f/2),S=p(s/2),M=p(l/2),b=p(f/2);switch(h){case"XYZ":this._x=S*v*g+_*M*b,this._y=_*M*g-S*v*b,this._z=_*v*b+S*M*g,this._w=_*v*g-S*M*b;break;case"YXZ":this._x=S*v*g+_*M*b,this._y=_*M*g-S*v*b,this._z=_*v*b-S*M*g,this._w=_*v*g+S*M*b;break;case"ZXY":this._x=S*v*g-_*M*b,this._y=_*M*g+S*v*b,this._z=_*v*b+S*M*g,this._w=_*v*g-S*M*b;break;case"ZYX":this._x=S*v*g-_*M*b,this._y=_*M*g+S*v*b,this._z=_*v*b-S*M*g,this._w=_*v*g+S*M*b;break;case"YZX":this._x=S*v*g+_*M*b,this._y=_*M*g+S*v*b,this._z=_*v*b-S*M*g,this._w=_*v*g-S*M*b;break;case"XZY":this._x=S*v*g-_*M*b,this._y=_*M*g-S*v*b,this._z=_*v*b+S*M*g,this._w=_*v*g+S*M*b;break;default:console.warn("THREE.Quaternion: .setFromEuler() encountered an unknown order: "+h)}return i===!0&&this._onChangeCallback(),this}setFromAxisAngle(e,i){const s=i/2,l=Math.sin(s);return this._x=e.x*l,this._y=e.y*l,this._z=e.z*l,this._w=Math.cos(s),this._onChangeCallback(),this}setFromRotationMatrix(e){const i=e.elements,s=i[0],l=i[4],f=i[8],h=i[1],d=i[5],p=i[9],_=i[2],v=i[6],g=i[10],S=s+d+g;if(S>0){const M=.5/Math.sqrt(S+1);this._w=.25/M,this._x=(v-p)*M,this._y=(f-_)*M,this._z=(h-l)*M}else if(s>d&&s>g){const M=2*Math.sqrt(1+s-d-g);this._w=(v-p)/M,this._x=.25*M,this._y=(l+h)/M,this._z=(f+_)/M}else if(d>g){const M=2*Math.sqrt(1+d-s-g);this._w=(f-_)/M,this._x=(l+h)/M,this._y=.25*M,this._z=(p+v)/M}else{const M=2*Math.sqrt(1+g-s-d);this._w=(h-l)/M,this._x=(f+_)/M,this._y=(p+v)/M,this._z=.25*M}return this._onChangeCallback(),this}setFromUnitVectors(e,i){let s=e.dot(i)+1;return s<Number.EPSILON?(s=0,Math.abs(e.x)>Math.abs(e.z)?(this._x=-e.y,this._y=e.x,this._z=0,this._w=s):(this._x=0,this._y=-e.z,this._z=e.y,this._w=s)):(this._x=e.y*i.z-e.z*i.y,this._y=e.z*i.x-e.x*i.z,this._z=e.x*i.y-e.y*i.x,this._w=s),this.normalize()}angleTo(e){return 2*Math.acos(Math.abs(qn(this.dot(e),-1,1)))}rotateTowards(e,i){const s=this.angleTo(e);if(s===0)return this;const l=Math.min(1,i/s);return this.slerp(e,l),this}identity(){return this.set(0,0,0,1)}invert(){return this.conjugate()}conjugate(){return this._x*=-1,this._y*=-1,this._z*=-1,this._onChangeCallback(),this}dot(e){return this._x*e._x+this._y*e._y+this._z*e._z+this._w*e._w}lengthSq(){return this._x*this._x+this._y*this._y+this._z*this._z+this._w*this._w}length(){return Math.sqrt(this._x*this._x+this._y*this._y+this._z*this._z+this._w*this._w)}normalize(){let e=this.length();return e===0?(this._x=0,this._y=0,this._z=0,this._w=1):(e=1/e,this._x=this._x*e,this._y=this._y*e,this._z=this._z*e,this._w=this._w*e),this._onChangeCallback(),this}multiply(e){return this.multiplyQuaternions(this,e)}premultiply(e){return this.multiplyQuaternions(e,this)}multiplyQuaternions(e,i){const s=e._x,l=e._y,f=e._z,h=e._w,d=i._x,p=i._y,_=i._z,v=i._w;return this._x=s*v+h*d+l*_-f*p,this._y=l*v+h*p+f*d-s*_,this._z=f*v+h*_+s*p-l*d,this._w=h*v-s*d-l*p-f*_,this._onChangeCallback(),this}slerp(e,i){if(i===0)return this;if(i===1)return this.copy(e);const s=this._x,l=this._y,f=this._z,h=this._w;let d=h*e._w+s*e._x+l*e._y+f*e._z;if(d<0?(this._w=-e._w,this._x=-e._x,this._y=-e._y,this._z=-e._z,d=-d):this.copy(e),d>=1)return this._w=h,this._x=s,this._y=l,this._z=f,this;const p=1-d*d;if(p<=Number.EPSILON){const M=1-i;return this._w=M*h+i*this._w,this._x=M*s+i*this._x,this._y=M*l+i*this._y,this._z=M*f+i*this._z,this.normalize(),this}const _=Math.sqrt(p),v=Math.atan2(_,d),g=Math.sin((1-i)*v)/_,S=Math.sin(i*v)/_;return this._w=h*g+this._w*S,this._x=s*g+this._x*S,this._y=l*g+this._y*S,this._z=f*g+this._z*S,this._onChangeCallback(),this}slerpQuaternions(e,i,s){return this.copy(e).slerp(i,s)}random(){const e=2*Math.PI*Math.random(),i=2*Math.PI*Math.random(),s=Math.random(),l=Math.sqrt(1-s),f=Math.sqrt(s);return this.set(l*Math.sin(e),l*Math.cos(e),f*Math.sin(i),f*Math.cos(i))}equals(e){return e._x===this._x&&e._y===this._y&&e._z===this._z&&e._w===this._w}fromArray(e,i=0){return this._x=e[i],this._y=e[i+1],this._z=e[i+2],this._w=e[i+3],this._onChangeCallback(),this}toArray(e=[],i=0){return e[i]=this._x,e[i+1]=this._y,e[i+2]=this._z,e[i+3]=this._w,e}fromBufferAttribute(e,i){return this._x=e.getX(i),this._y=e.getY(i),this._z=e.getZ(i),this._w=e.getW(i),this._onChangeCallback(),this}toJSON(){return this.toArray()}_onChange(e){return this._onChangeCallback=e,this}_onChangeCallback(){}*[Symbol.iterator](){yield this._x,yield this._y,yield this._z,yield this._w}}class rt{constructor(e=0,i=0,s=0){rt.prototype.isVector3=!0,this.x=e,this.y=i,this.z=s}set(e,i,s){return s===void 0&&(s=this.z),this.x=e,this.y=i,this.z=s,this}setScalar(e){return this.x=e,this.y=e,this.z=e,this}setX(e){return this.x=e,this}setY(e){return this.y=e,this}setZ(e){return this.z=e,this}setComponent(e,i){switch(e){case 0:this.x=i;break;case 1:this.y=i;break;case 2:this.z=i;break;default:throw new Error("index is out of range: "+e)}return this}getComponent(e){switch(e){case 0:return this.x;case 1:return this.y;case 2:return this.z;default:throw new Error("index is out of range: "+e)}}clone(){return new this.constructor(this.x,this.y,this.z)}copy(e){return this.x=e.x,this.y=e.y,this.z=e.z,this}add(e){return this.x+=e.x,this.y+=e.y,this.z+=e.z,this}addScalar(e){return this.x+=e,this.y+=e,this.z+=e,this}addVectors(e,i){return this.x=e.x+i.x,this.y=e.y+i.y,this.z=e.z+i.z,this}addScaledVector(e,i){return this.x+=e.x*i,this.y+=e.y*i,this.z+=e.z*i,this}sub(e){return this.x-=e.x,this.y-=e.y,this.z-=e.z,this}subScalar(e){return this.x-=e,this.y-=e,this.z-=e,this}subVectors(e,i){return this.x=e.x-i.x,this.y=e.y-i.y,this.z=e.z-i.z,this}multiply(e){return this.x*=e.x,this.y*=e.y,this.z*=e.z,this}multiplyScalar(e){return this.x*=e,this.y*=e,this.z*=e,this}multiplyVectors(e,i){return this.x=e.x*i.x,this.y=e.y*i.y,this.z=e.z*i.z,this}applyEuler(e){return this.applyQuaternion(Nv.setFromEuler(e))}applyAxisAngle(e,i){return this.applyQuaternion(Nv.setFromAxisAngle(e,i))}applyMatrix3(e){const i=this.x,s=this.y,l=this.z,f=e.elements;return this.x=f[0]*i+f[3]*s+f[6]*l,this.y=f[1]*i+f[4]*s+f[7]*l,this.z=f[2]*i+f[5]*s+f[8]*l,this}applyNormalMatrix(e){return this.applyMatrix3(e).normalize()}applyMatrix4(e){const i=this.x,s=this.y,l=this.z,f=e.elements,h=1/(f[3]*i+f[7]*s+f[11]*l+f[15]);return this.x=(f[0]*i+f[4]*s+f[8]*l+f[12])*h,this.y=(f[1]*i+f[5]*s+f[9]*l+f[13])*h,this.z=(f[2]*i+f[6]*s+f[10]*l+f[14])*h,this}applyQuaternion(e){const i=this.x,s=this.y,l=this.z,f=e.x,h=e.y,d=e.z,p=e.w,_=2*(h*l-d*s),v=2*(d*i-f*l),g=2*(f*s-h*i);return this.x=i+p*_+h*g-d*v,this.y=s+p*v+d*_-f*g,this.z=l+p*g+f*v-h*_,this}project(e){return this.applyMatrix4(e.matrixWorldInverse).applyMatrix4(e.projectionMatrix)}unproject(e){return this.applyMatrix4(e.projectionMatrixInverse).applyMatrix4(e.matrixWorld)}transformDirection(e){const i=this.x,s=this.y,l=this.z,f=e.elements;return this.x=f[0]*i+f[4]*s+f[8]*l,this.y=f[1]*i+f[5]*s+f[9]*l,this.z=f[2]*i+f[6]*s+f[10]*l,this.normalize()}divide(e){return this.x/=e.x,this.y/=e.y,this.z/=e.z,this}divideScalar(e){return this.multiplyScalar(1/e)}min(e){return this.x=Math.min(this.x,e.x),this.y=Math.min(this.y,e.y),this.z=Math.min(this.z,e.z),this}max(e){return this.x=Math.max(this.x,e.x),this.y=Math.max(this.y,e.y),this.z=Math.max(this.z,e.z),this}clamp(e,i){return this.x=Math.max(e.x,Math.min(i.x,this.x)),this.y=Math.max(e.y,Math.min(i.y,this.y)),this.z=Math.max(e.z,Math.min(i.z,this.z)),this}clampScalar(e,i){return this.x=Math.max(e,Math.min(i,this.x)),this.y=Math.max(e,Math.min(i,this.y)),this.z=Math.max(e,Math.min(i,this.z)),this}clampLength(e,i){const s=this.length();return this.divideScalar(s||1).multiplyScalar(Math.max(e,Math.min(i,s)))}floor(){return this.x=Math.floor(this.x),this.y=Math.floor(this.y),this.z=Math.floor(this.z),this}ceil(){return this.x=Math.ceil(this.x),this.y=Math.ceil(this.y),this.z=Math.ceil(this.z),this}round(){return this.x=Math.round(this.x),this.y=Math.round(this.y),this.z=Math.round(this.z),this}roundToZero(){return this.x=Math.trunc(this.x),this.y=Math.trunc(this.y),this.z=Math.trunc(this.z),this}negate(){return this.x=-this.x,this.y=-this.y,this.z=-this.z,this}dot(e){return this.x*e.x+this.y*e.y+this.z*e.z}lengthSq(){return this.x*this.x+this.y*this.y+this.z*this.z}length(){return Math.sqrt(this.x*this.x+this.y*this.y+this.z*this.z)}manhattanLength(){return Math.abs(this.x)+Math.abs(this.y)+Math.abs(this.z)}normalize(){return this.divideScalar(this.length()||1)}setLength(e){return this.normalize().multiplyScalar(e)}lerp(e,i){return this.x+=(e.x-this.x)*i,this.y+=(e.y-this.y)*i,this.z+=(e.z-this.z)*i,this}lerpVectors(e,i,s){return this.x=e.x+(i.x-e.x)*s,this.y=e.y+(i.y-e.y)*s,this.z=e.z+(i.z-e.z)*s,this}cross(e){return this.crossVectors(this,e)}crossVectors(e,i){const s=e.x,l=e.y,f=e.z,h=i.x,d=i.y,p=i.z;return this.x=l*p-f*d,this.y=f*h-s*p,this.z=s*d-l*h,this}projectOnVector(e){const i=e.lengthSq();if(i===0)return this.set(0,0,0);const s=e.dot(this)/i;return this.copy(e).multiplyScalar(s)}projectOnPlane(e){return yd.copy(this).projectOnVector(e),this.sub(yd)}reflect(e){return this.sub(yd.copy(e).multiplyScalar(2*this.dot(e)))}angleTo(e){const i=Math.sqrt(this.lengthSq()*e.lengthSq());if(i===0)return Math.PI/2;const s=this.dot(e)/i;return Math.acos(qn(s,-1,1))}distanceTo(e){return Math.sqrt(this.distanceToSquared(e))}distanceToSquared(e){const i=this.x-e.x,s=this.y-e.y,l=this.z-e.z;return i*i+s*s+l*l}manhattanDistanceTo(e){return Math.abs(this.x-e.x)+Math.abs(this.y-e.y)+Math.abs(this.z-e.z)}setFromSpherical(e){return this.setFromSphericalCoords(e.radius,e.phi,e.theta)}setFromSphericalCoords(e,i,s){const l=Math.sin(i)*e;return this.x=l*Math.sin(s),this.y=Math.cos(i)*e,this.z=l*Math.cos(s),this}setFromCylindrical(e){return this.setFromCylindricalCoords(e.radius,e.theta,e.y)}setFromCylindricalCoords(e,i,s){return this.x=e*Math.sin(i),this.y=s,this.z=e*Math.cos(i),this}setFromMatrixPosition(e){const i=e.elements;return this.x=i[12],this.y=i[13],this.z=i[14],this}setFromMatrixScale(e){const i=this.setFromMatrixColumn(e,0).length(),s=this.setFromMatrixColumn(e,1).length(),l=this.setFromMatrixColumn(e,2).length();return this.x=i,this.y=s,this.z=l,this}setFromMatrixColumn(e,i){return this.fromArray(e.elements,i*4)}setFromMatrix3Column(e,i){return this.fromArray(e.elements,i*3)}setFromEuler(e){return this.x=e._x,this.y=e._y,this.z=e._z,this}setFromColor(e){return this.x=e.r,this.y=e.g,this.z=e.b,this}equals(e){return e.x===this.x&&e.y===this.y&&e.z===this.z}fromArray(e,i=0){return this.x=e[i],this.y=e[i+1],this.z=e[i+2],this}toArray(e=[],i=0){return e[i]=this.x,e[i+1]=this.y,e[i+2]=this.z,e}fromBufferAttribute(e,i){return this.x=e.getX(i),this.y=e.getY(i),this.z=e.getZ(i),this}random(){return this.x=Math.random(),this.y=Math.random(),this.z=Math.random(),this}randomDirection(){const e=Math.random()*Math.PI*2,i=Math.random()*2-1,s=Math.sqrt(1-i*i);return this.x=s*Math.cos(e),this.y=i,this.z=s*Math.sin(e),this}*[Symbol.iterator](){yield this.x,yield this.y,yield this.z}}const yd=new rt,Nv=new _l;class vl{constructor(e=new rt(1/0,1/0,1/0),i=new rt(-1/0,-1/0,-1/0)){this.isBox3=!0,this.min=e,this.max=i}set(e,i){return this.min.copy(e),this.max.copy(i),this}setFromArray(e){this.makeEmpty();for(let i=0,s=e.length;i<s;i+=3)this.expandByPoint(Ci.fromArray(e,i));return this}setFromBufferAttribute(e){this.makeEmpty();for(let i=0,s=e.count;i<s;i++)this.expandByPoint(Ci.fromBufferAttribute(e,i));return this}setFromPoints(e){this.makeEmpty();for(let i=0,s=e.length;i<s;i++)this.expandByPoint(e[i]);return this}setFromCenterAndSize(e,i){const s=Ci.copy(i).multiplyScalar(.5);return this.min.copy(e).sub(s),this.max.copy(e).add(s),this}setFromObject(e,i=!1){return this.makeEmpty(),this.expandByObject(e,i)}clone(){return new this.constructor().copy(this)}copy(e){return this.min.copy(e.min),this.max.copy(e.max),this}makeEmpty(){return this.min.x=this.min.y=this.min.z=1/0,this.max.x=this.max.y=this.max.z=-1/0,this}isEmpty(){return this.max.x<this.min.x||this.max.y<this.min.y||this.max.z<this.min.z}getCenter(e){return this.isEmpty()?e.set(0,0,0):e.addVectors(this.min,this.max).multiplyScalar(.5)}getSize(e){return this.isEmpty()?e.set(0,0,0):e.subVectors(this.max,this.min)}expandByPoint(e){return this.min.min(e),this.max.max(e),this}expandByVector(e){return this.min.sub(e),this.max.add(e),this}expandByScalar(e){return this.min.addScalar(-e),this.max.addScalar(e),this}expandByObject(e,i=!1){e.updateWorldMatrix(!1,!1);const s=e.geometry;if(s!==void 0){const f=s.getAttribute("position");if(i===!0&&f!==void 0&&e.isInstancedMesh!==!0)for(let h=0,d=f.count;h<d;h++)e.isMesh===!0?e.getVertexPosition(h,Ci):Ci.fromBufferAttribute(f,h),Ci.applyMatrix4(e.matrixWorld),this.expandByPoint(Ci);else e.boundingBox!==void 0?(e.boundingBox===null&&e.computeBoundingBox(),Wc.copy(e.boundingBox)):(s.boundingBox===null&&s.computeBoundingBox(),Wc.copy(s.boundingBox)),Wc.applyMatrix4(e.matrixWorld),this.union(Wc)}const l=e.children;for(let f=0,h=l.length;f<h;f++)this.expandByObject(l[f],i);return this}containsPoint(e){return e.x>=this.min.x&&e.x<=this.max.x&&e.y>=this.min.y&&e.y<=this.max.y&&e.z>=this.min.z&&e.z<=this.max.z}containsBox(e){return this.min.x<=e.min.x&&e.max.x<=this.max.x&&this.min.y<=e.min.y&&e.max.y<=this.max.y&&this.min.z<=e.min.z&&e.max.z<=this.max.z}getParameter(e,i){return i.set((e.x-this.min.x)/(this.max.x-this.min.x),(e.y-this.min.y)/(this.max.y-this.min.y),(e.z-this.min.z)/(this.max.z-this.min.z))}intersectsBox(e){return e.max.x>=this.min.x&&e.min.x<=this.max.x&&e.max.y>=this.min.y&&e.min.y<=this.max.y&&e.max.z>=this.min.z&&e.min.z<=this.max.z}intersectsSphere(e){return this.clampPoint(e.center,Ci),Ci.distanceToSquared(e.center)<=e.radius*e.radius}intersectsPlane(e){let i,s;return e.normal.x>0?(i=e.normal.x*this.min.x,s=e.normal.x*this.max.x):(i=e.normal.x*this.max.x,s=e.normal.x*this.min.x),e.normal.y>0?(i+=e.normal.y*this.min.y,s+=e.normal.y*this.max.y):(i+=e.normal.y*this.max.y,s+=e.normal.y*this.min.y),e.normal.z>0?(i+=e.normal.z*this.min.z,s+=e.normal.z*this.max.z):(i+=e.normal.z*this.max.z,s+=e.normal.z*this.min.z),i<=-e.constant&&s>=-e.constant}intersectsTriangle(e){if(this.isEmpty())return!1;this.getCenter(ol),jc.subVectors(this.max,ol),Fs.subVectors(e.a,ol),Hs.subVectors(e.b,ol),Gs.subVectors(e.c,ol),tr.subVectors(Hs,Fs),er.subVectors(Gs,Hs),Br.subVectors(Fs,Gs);let i=[0,-tr.z,tr.y,0,-er.z,er.y,0,-Br.z,Br.y,tr.z,0,-tr.x,er.z,0,-er.x,Br.z,0,-Br.x,-tr.y,tr.x,0,-er.y,er.x,0,-Br.y,Br.x,0];return!Md(i,Fs,Hs,Gs,jc)||(i=[1,0,0,0,1,0,0,0,1],!Md(i,Fs,Hs,Gs,jc))?!1:(Zc.crossVectors(tr,er),i=[Zc.x,Zc.y,Zc.z],Md(i,Fs,Hs,Gs,jc))}clampPoint(e,i){return i.copy(e).clamp(this.min,this.max)}distanceToPoint(e){return this.clampPoint(e,Ci).distanceTo(e)}getBoundingSphere(e){return this.isEmpty()?e.makeEmpty():(this.getCenter(e.center),e.radius=this.getSize(Ci).length()*.5),e}intersect(e){return this.min.max(e.min),this.max.min(e.max),this.isEmpty()&&this.makeEmpty(),this}union(e){return this.min.min(e.min),this.max.max(e.max),this}applyMatrix4(e){return this.isEmpty()?this:(da[0].set(this.min.x,this.min.y,this.min.z).applyMatrix4(e),da[1].set(this.min.x,this.min.y,this.max.z).applyMatrix4(e),da[2].set(this.min.x,this.max.y,this.min.z).applyMatrix4(e),da[3].set(this.min.x,this.max.y,this.max.z).applyMatrix4(e),da[4].set(this.max.x,this.min.y,this.min.z).applyMatrix4(e),da[5].set(this.max.x,this.min.y,this.max.z).applyMatrix4(e),da[6].set(this.max.x,this.max.y,this.min.z).applyMatrix4(e),da[7].set(this.max.x,this.max.y,this.max.z).applyMatrix4(e),this.setFromPoints(da),this)}translate(e){return this.min.add(e),this.max.add(e),this}equals(e){return e.min.equals(this.min)&&e.max.equals(this.max)}}const da=[new rt,new rt,new rt,new rt,new rt,new rt,new rt,new rt],Ci=new rt,Wc=new vl,Fs=new rt,Hs=new rt,Gs=new rt,tr=new rt,er=new rt,Br=new rt,ol=new rt,jc=new rt,Zc=new rt,Fr=new rt;function Md(o,e,i,s,l){for(let f=0,h=o.length-3;f<=h;f+=3){Fr.fromArray(o,f);const d=l.x*Math.abs(Fr.x)+l.y*Math.abs(Fr.y)+l.z*Math.abs(Fr.z),p=e.dot(Fr),_=i.dot(Fr),v=s.dot(Fr);if(Math.max(-Math.max(p,_,v),Math.min(p,_,v))>d)return!1}return!0}const VT=new vl,ll=new rt,Ed=new rt;class wu{constructor(e=new rt,i=-1){this.isSphere=!0,this.center=e,this.radius=i}set(e,i){return this.center.copy(e),this.radius=i,this}setFromPoints(e,i){const s=this.center;i!==void 0?s.copy(i):VT.setFromPoints(e).getCenter(s);let l=0;for(let f=0,h=e.length;f<h;f++)l=Math.max(l,s.distanceToSquared(e[f]));return this.radius=Math.sqrt(l),this}copy(e){return this.center.copy(e.center),this.radius=e.radius,this}isEmpty(){return this.radius<0}makeEmpty(){return this.center.set(0,0,0),this.radius=-1,this}containsPoint(e){return e.distanceToSquared(this.center)<=this.radius*this.radius}distanceToPoint(e){return e.distanceTo(this.center)-this.radius}intersectsSphere(e){const i=this.radius+e.radius;return e.center.distanceToSquared(this.center)<=i*i}intersectsBox(e){return e.intersectsSphere(this)}intersectsPlane(e){return Math.abs(e.distanceToPoint(this.center))<=this.radius}clampPoint(e,i){const s=this.center.distanceToSquared(e);return i.copy(e),s>this.radius*this.radius&&(i.sub(this.center).normalize(),i.multiplyScalar(this.radius).add(this.center)),i}getBoundingBox(e){return this.isEmpty()?(e.makeEmpty(),e):(e.set(this.center,this.center),e.expandByScalar(this.radius),e)}applyMatrix4(e){return this.center.applyMatrix4(e),this.radius=this.radius*e.getMaxScaleOnAxis(),this}translate(e){return this.center.add(e),this}expandByPoint(e){if(this.isEmpty())return this.center.copy(e),this.radius=0,this;ll.subVectors(e,this.center);const i=ll.lengthSq();if(i>this.radius*this.radius){const s=Math.sqrt(i),l=(s-this.radius)*.5;this.center.addScaledVector(ll,l/s),this.radius+=l}return this}union(e){return e.isEmpty()?this:this.isEmpty()?(this.copy(e),this):(this.center.equals(e.center)===!0?this.radius=Math.max(this.radius,e.radius):(Ed.subVectors(e.center,this.center).setLength(e.radius),this.expandByPoint(ll.copy(e.center).add(Ed)),this.expandByPoint(ll.copy(e.center).sub(Ed))),this)}equals(e){return e.center.equals(this.center)&&e.radius===this.radius}clone(){return new this.constructor().copy(this)}}const pa=new rt,Td=new rt,Kc=new rt,nr=new rt,bd=new rt,Qc=new rt,Ad=new rt;class qp{constructor(e=new rt,i=new rt(0,0,-1)){this.origin=e,this.direction=i}set(e,i){return this.origin.copy(e),this.direction.copy(i),this}copy(e){return this.origin.copy(e.origin),this.direction.copy(e.direction),this}at(e,i){return i.copy(this.origin).addScaledVector(this.direction,e)}lookAt(e){return this.direction.copy(e).sub(this.origin).normalize(),this}recast(e){return this.origin.copy(this.at(e,pa)),this}closestPointToPoint(e,i){i.subVectors(e,this.origin);const s=i.dot(this.direction);return s<0?i.copy(this.origin):i.copy(this.origin).addScaledVector(this.direction,s)}distanceToPoint(e){return Math.sqrt(this.distanceSqToPoint(e))}distanceSqToPoint(e){const i=pa.subVectors(e,this.origin).dot(this.direction);return i<0?this.origin.distanceToSquared(e):(pa.copy(this.origin).addScaledVector(this.direction,i),pa.distanceToSquared(e))}distanceSqToSegment(e,i,s,l){Td.copy(e).add(i).multiplyScalar(.5),Kc.copy(i).sub(e).normalize(),nr.copy(this.origin).sub(Td);const f=e.distanceTo(i)*.5,h=-this.direction.dot(Kc),d=nr.dot(this.direction),p=-nr.dot(Kc),_=nr.lengthSq(),v=Math.abs(1-h*h);let g,S,M,b;if(v>0)if(g=h*p-d,S=h*d-p,b=f*v,g>=0)if(S>=-b)if(S<=b){const C=1/v;g*=C,S*=C,M=g*(g+h*S+2*d)+S*(h*g+S+2*p)+_}else S=f,g=Math.max(0,-(h*S+d)),M=-g*g+S*(S+2*p)+_;else S=-f,g=Math.max(0,-(h*S+d)),M=-g*g+S*(S+2*p)+_;else S<=-b?(g=Math.max(0,-(-h*f+d)),S=g>0?-f:Math.min(Math.max(-f,-p),f),M=-g*g+S*(S+2*p)+_):S<=b?(g=0,S=Math.min(Math.max(-f,-p),f),M=S*(S+2*p)+_):(g=Math.max(0,-(h*f+d)),S=g>0?f:Math.min(Math.max(-f,-p),f),M=-g*g+S*(S+2*p)+_);else S=h>0?-f:f,g=Math.max(0,-(h*S+d)),M=-g*g+S*(S+2*p)+_;return s&&s.copy(this.origin).addScaledVector(this.direction,g),l&&l.copy(Td).addScaledVector(Kc,S),M}intersectSphere(e,i){pa.subVectors(e.center,this.origin);const s=pa.dot(this.direction),l=pa.dot(pa)-s*s,f=e.radius*e.radius;if(l>f)return null;const h=Math.sqrt(f-l),d=s-h,p=s+h;return p<0?null:d<0?this.at(p,i):this.at(d,i)}intersectsSphere(e){return this.distanceSqToPoint(e.center)<=e.radius*e.radius}distanceToPlane(e){const i=e.normal.dot(this.direction);if(i===0)return e.distanceToPoint(this.origin)===0?0:null;const s=-(this.origin.dot(e.normal)+e.constant)/i;return s>=0?s:null}intersectPlane(e,i){const s=this.distanceToPlane(e);return s===null?null:this.at(s,i)}intersectsPlane(e){const i=e.distanceToPoint(this.origin);return i===0||e.normal.dot(this.direction)*i<0}intersectBox(e,i){let s,l,f,h,d,p;const _=1/this.direction.x,v=1/this.direction.y,g=1/this.direction.z,S=this.origin;return _>=0?(s=(e.min.x-S.x)*_,l=(e.max.x-S.x)*_):(s=(e.max.x-S.x)*_,l=(e.min.x-S.x)*_),v>=0?(f=(e.min.y-S.y)*v,h=(e.max.y-S.y)*v):(f=(e.max.y-S.y)*v,h=(e.min.y-S.y)*v),s>h||f>l||((f>s||isNaN(s))&&(s=f),(h<l||isNaN(l))&&(l=h),g>=0?(d=(e.min.z-S.z)*g,p=(e.max.z-S.z)*g):(d=(e.max.z-S.z)*g,p=(e.min.z-S.z)*g),s>p||d>l)||((d>s||s!==s)&&(s=d),(p<l||l!==l)&&(l=p),l<0)?null:this.at(s>=0?s:l,i)}intersectsBox(e){return this.intersectBox(e,pa)!==null}intersectTriangle(e,i,s,l,f){bd.subVectors(i,e),Qc.subVectors(s,e),Ad.crossVectors(bd,Qc);let h=this.direction.dot(Ad),d;if(h>0){if(l)return null;d=1}else if(h<0)d=-1,h=-h;else return null;nr.subVectors(this.origin,e);const p=d*this.direction.dot(Qc.crossVectors(nr,Qc));if(p<0)return null;const _=d*this.direction.dot(bd.cross(nr));if(_<0||p+_>h)return null;const v=-d*nr.dot(Ad);return v<0?null:this.at(v/h,f)}applyMatrix4(e){return this.origin.applyMatrix4(e),this.direction.transformDirection(e),this}equals(e){return e.origin.equals(this.origin)&&e.direction.equals(this.direction)}clone(){return new this.constructor().copy(this)}}class We{constructor(e,i,s,l,f,h,d,p,_,v,g,S,M,b,C,y){We.prototype.isMatrix4=!0,this.elements=[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],e!==void 0&&this.set(e,i,s,l,f,h,d,p,_,v,g,S,M,b,C,y)}set(e,i,s,l,f,h,d,p,_,v,g,S,M,b,C,y){const x=this.elements;return x[0]=e,x[4]=i,x[8]=s,x[12]=l,x[1]=f,x[5]=h,x[9]=d,x[13]=p,x[2]=_,x[6]=v,x[10]=g,x[14]=S,x[3]=M,x[7]=b,x[11]=C,x[15]=y,this}identity(){return this.set(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1),this}clone(){return new We().fromArray(this.elements)}copy(e){const i=this.elements,s=e.elements;return i[0]=s[0],i[1]=s[1],i[2]=s[2],i[3]=s[3],i[4]=s[4],i[5]=s[5],i[6]=s[6],i[7]=s[7],i[8]=s[8],i[9]=s[9],i[10]=s[10],i[11]=s[11],i[12]=s[12],i[13]=s[13],i[14]=s[14],i[15]=s[15],this}copyPosition(e){const i=this.elements,s=e.elements;return i[12]=s[12],i[13]=s[13],i[14]=s[14],this}setFromMatrix3(e){const i=e.elements;return this.set(i[0],i[3],i[6],0,i[1],i[4],i[7],0,i[2],i[5],i[8],0,0,0,0,1),this}extractBasis(e,i,s){return e.setFromMatrixColumn(this,0),i.setFromMatrixColumn(this,1),s.setFromMatrixColumn(this,2),this}makeBasis(e,i,s){return this.set(e.x,i.x,s.x,0,e.y,i.y,s.y,0,e.z,i.z,s.z,0,0,0,0,1),this}extractRotation(e){const i=this.elements,s=e.elements,l=1/Vs.setFromMatrixColumn(e,0).length(),f=1/Vs.setFromMatrixColumn(e,1).length(),h=1/Vs.setFromMatrixColumn(e,2).length();return i[0]=s[0]*l,i[1]=s[1]*l,i[2]=s[2]*l,i[3]=0,i[4]=s[4]*f,i[5]=s[5]*f,i[6]=s[6]*f,i[7]=0,i[8]=s[8]*h,i[9]=s[9]*h,i[10]=s[10]*h,i[11]=0,i[12]=0,i[13]=0,i[14]=0,i[15]=1,this}makeRotationFromEuler(e){const i=this.elements,s=e.x,l=e.y,f=e.z,h=Math.cos(s),d=Math.sin(s),p=Math.cos(l),_=Math.sin(l),v=Math.cos(f),g=Math.sin(f);if(e.order==="XYZ"){const S=h*v,M=h*g,b=d*v,C=d*g;i[0]=p*v,i[4]=-p*g,i[8]=_,i[1]=M+b*_,i[5]=S-C*_,i[9]=-d*p,i[2]=C-S*_,i[6]=b+M*_,i[10]=h*p}else if(e.order==="YXZ"){const S=p*v,M=p*g,b=_*v,C=_*g;i[0]=S+C*d,i[4]=b*d-M,i[8]=h*_,i[1]=h*g,i[5]=h*v,i[9]=-d,i[2]=M*d-b,i[6]=C+S*d,i[10]=h*p}else if(e.order==="ZXY"){const S=p*v,M=p*g,b=_*v,C=_*g;i[0]=S-C*d,i[4]=-h*g,i[8]=b+M*d,i[1]=M+b*d,i[5]=h*v,i[9]=C-S*d,i[2]=-h*_,i[6]=d,i[10]=h*p}else if(e.order==="ZYX"){const S=h*v,M=h*g,b=d*v,C=d*g;i[0]=p*v,i[4]=b*_-M,i[8]=S*_+C,i[1]=p*g,i[5]=C*_+S,i[9]=M*_-b,i[2]=-_,i[6]=d*p,i[10]=h*p}else if(e.order==="YZX"){const S=h*p,M=h*_,b=d*p,C=d*_;i[0]=p*v,i[4]=C-S*g,i[8]=b*g+M,i[1]=g,i[5]=h*v,i[9]=-d*v,i[2]=-_*v,i[6]=M*g+b,i[10]=S-C*g}else if(e.order==="XZY"){const S=h*p,M=h*_,b=d*p,C=d*_;i[0]=p*v,i[4]=-g,i[8]=_*v,i[1]=S*g+C,i[5]=h*v,i[9]=M*g-b,i[2]=b*g-M,i[6]=d*v,i[10]=C*g+S}return i[3]=0,i[7]=0,i[11]=0,i[12]=0,i[13]=0,i[14]=0,i[15]=1,this}makeRotationFromQuaternion(e){return this.compose(kT,e,XT)}lookAt(e,i,s){const l=this.elements;return ri.subVectors(e,i),ri.lengthSq()===0&&(ri.z=1),ri.normalize(),ir.crossVectors(s,ri),ir.lengthSq()===0&&(Math.abs(s.z)===1?ri.x+=1e-4:ri.z+=1e-4,ri.normalize(),ir.crossVectors(s,ri)),ir.normalize(),Jc.crossVectors(ri,ir),l[0]=ir.x,l[4]=Jc.x,l[8]=ri.x,l[1]=ir.y,l[5]=Jc.y,l[9]=ri.y,l[2]=ir.z,l[6]=Jc.z,l[10]=ri.z,this}multiply(e){return this.multiplyMatrices(this,e)}premultiply(e){return this.multiplyMatrices(e,this)}multiplyMatrices(e,i){const s=e.elements,l=i.elements,f=this.elements,h=s[0],d=s[4],p=s[8],_=s[12],v=s[1],g=s[5],S=s[9],M=s[13],b=s[2],C=s[6],y=s[10],x=s[14],z=s[3],P=s[7],U=s[11],nt=s[15],G=l[0],O=l[4],F=l[8],D=l[12],w=l[1],B=l[5],ut=l[9],ct=l[13],gt=l[2],st=l[6],q=l[10],it=l[14],j=l[3],St=l[7],yt=l[11],Gt=l[15];return f[0]=h*G+d*w+p*gt+_*j,f[4]=h*O+d*B+p*st+_*St,f[8]=h*F+d*ut+p*q+_*yt,f[12]=h*D+d*ct+p*it+_*Gt,f[1]=v*G+g*w+S*gt+M*j,f[5]=v*O+g*B+S*st+M*St,f[9]=v*F+g*ut+S*q+M*yt,f[13]=v*D+g*ct+S*it+M*Gt,f[2]=b*G+C*w+y*gt+x*j,f[6]=b*O+C*B+y*st+x*St,f[10]=b*F+C*ut+y*q+x*yt,f[14]=b*D+C*ct+y*it+x*Gt,f[3]=z*G+P*w+U*gt+nt*j,f[7]=z*O+P*B+U*st+nt*St,f[11]=z*F+P*ut+U*q+nt*yt,f[15]=z*D+P*ct+U*it+nt*Gt,this}multiplyScalar(e){const i=this.elements;return i[0]*=e,i[4]*=e,i[8]*=e,i[12]*=e,i[1]*=e,i[5]*=e,i[9]*=e,i[13]*=e,i[2]*=e,i[6]*=e,i[10]*=e,i[14]*=e,i[3]*=e,i[7]*=e,i[11]*=e,i[15]*=e,this}determinant(){const e=this.elements,i=e[0],s=e[4],l=e[8],f=e[12],h=e[1],d=e[5],p=e[9],_=e[13],v=e[2],g=e[6],S=e[10],M=e[14],b=e[3],C=e[7],y=e[11],x=e[15];return b*(+f*p*g-l*_*g-f*d*S+s*_*S+l*d*M-s*p*M)+C*(+i*p*M-i*_*S+f*h*S-l*h*M+l*_*v-f*p*v)+y*(+i*_*g-i*d*M-f*h*g+s*h*M+f*d*v-s*_*v)+x*(-l*d*v-i*p*g+i*d*S+l*h*g-s*h*S+s*p*v)}transpose(){const e=this.elements;let i;return i=e[1],e[1]=e[4],e[4]=i,i=e[2],e[2]=e[8],e[8]=i,i=e[6],e[6]=e[9],e[9]=i,i=e[3],e[3]=e[12],e[12]=i,i=e[7],e[7]=e[13],e[13]=i,i=e[11],e[11]=e[14],e[14]=i,this}setPosition(e,i,s){const l=this.elements;return e.isVector3?(l[12]=e.x,l[13]=e.y,l[14]=e.z):(l[12]=e,l[13]=i,l[14]=s),this}invert(){const e=this.elements,i=e[0],s=e[1],l=e[2],f=e[3],h=e[4],d=e[5],p=e[6],_=e[7],v=e[8],g=e[9],S=e[10],M=e[11],b=e[12],C=e[13],y=e[14],x=e[15],z=g*y*_-C*S*_+C*p*M-d*y*M-g*p*x+d*S*x,P=b*S*_-v*y*_-b*p*M+h*y*M+v*p*x-h*S*x,U=v*C*_-b*g*_+b*d*M-h*C*M-v*d*x+h*g*x,nt=b*g*p-v*C*p-b*d*S+h*C*S+v*d*y-h*g*y,G=i*z+s*P+l*U+f*nt;if(G===0)return this.set(0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0);const O=1/G;return e[0]=z*O,e[1]=(C*S*f-g*y*f-C*l*M+s*y*M+g*l*x-s*S*x)*O,e[2]=(d*y*f-C*p*f+C*l*_-s*y*_-d*l*x+s*p*x)*O,e[3]=(g*p*f-d*S*f-g*l*_+s*S*_+d*l*M-s*p*M)*O,e[4]=P*O,e[5]=(v*y*f-b*S*f+b*l*M-i*y*M-v*l*x+i*S*x)*O,e[6]=(b*p*f-h*y*f-b*l*_+i*y*_+h*l*x-i*p*x)*O,e[7]=(h*S*f-v*p*f+v*l*_-i*S*_-h*l*M+i*p*M)*O,e[8]=U*O,e[9]=(b*g*f-v*C*f-b*s*M+i*C*M+v*s*x-i*g*x)*O,e[10]=(h*C*f-b*d*f+b*s*_-i*C*_-h*s*x+i*d*x)*O,e[11]=(v*d*f-h*g*f-v*s*_+i*g*_+h*s*M-i*d*M)*O,e[12]=nt*O,e[13]=(v*C*l-b*g*l+b*s*S-i*C*S-v*s*y+i*g*y)*O,e[14]=(b*d*l-h*C*l-b*s*p+i*C*p+h*s*y-i*d*y)*O,e[15]=(h*g*l-v*d*l+v*s*p-i*g*p-h*s*S+i*d*S)*O,this}scale(e){const i=this.elements,s=e.x,l=e.y,f=e.z;return i[0]*=s,i[4]*=l,i[8]*=f,i[1]*=s,i[5]*=l,i[9]*=f,i[2]*=s,i[6]*=l,i[10]*=f,i[3]*=s,i[7]*=l,i[11]*=f,this}getMaxScaleOnAxis(){const e=this.elements,i=e[0]*e[0]+e[1]*e[1]+e[2]*e[2],s=e[4]*e[4]+e[5]*e[5]+e[6]*e[6],l=e[8]*e[8]+e[9]*e[9]+e[10]*e[10];return Math.sqrt(Math.max(i,s,l))}makeTranslation(e,i,s){return e.isVector3?this.set(1,0,0,e.x,0,1,0,e.y,0,0,1,e.z,0,0,0,1):this.set(1,0,0,e,0,1,0,i,0,0,1,s,0,0,0,1),this}makeRotationX(e){const i=Math.cos(e),s=Math.sin(e);return this.set(1,0,0,0,0,i,-s,0,0,s,i,0,0,0,0,1),this}makeRotationY(e){const i=Math.cos(e),s=Math.sin(e);return this.set(i,0,s,0,0,1,0,0,-s,0,i,0,0,0,0,1),this}makeRotationZ(e){const i=Math.cos(e),s=Math.sin(e);return this.set(i,-s,0,0,s,i,0,0,0,0,1,0,0,0,0,1),this}makeRotationAxis(e,i){const s=Math.cos(i),l=Math.sin(i),f=1-s,h=e.x,d=e.y,p=e.z,_=f*h,v=f*d;return this.set(_*h+s,_*d-l*p,_*p+l*d,0,_*d+l*p,v*d+s,v*p-l*h,0,_*p-l*d,v*p+l*h,f*p*p+s,0,0,0,0,1),this}makeScale(e,i,s){return this.set(e,0,0,0,0,i,0,0,0,0,s,0,0,0,0,1),this}makeShear(e,i,s,l,f,h){return this.set(1,s,f,0,e,1,h,0,i,l,1,0,0,0,0,1),this}compose(e,i,s){const l=this.elements,f=i._x,h=i._y,d=i._z,p=i._w,_=f+f,v=h+h,g=d+d,S=f*_,M=f*v,b=f*g,C=h*v,y=h*g,x=d*g,z=p*_,P=p*v,U=p*g,nt=s.x,G=s.y,O=s.z;return l[0]=(1-(C+x))*nt,l[1]=(M+U)*nt,l[2]=(b-P)*nt,l[3]=0,l[4]=(M-U)*G,l[5]=(1-(S+x))*G,l[6]=(y+z)*G,l[7]=0,l[8]=(b+P)*O,l[9]=(y-z)*O,l[10]=(1-(S+C))*O,l[11]=0,l[12]=e.x,l[13]=e.y,l[14]=e.z,l[15]=1,this}decompose(e,i,s){const l=this.elements;let f=Vs.set(l[0],l[1],l[2]).length();const h=Vs.set(l[4],l[5],l[6]).length(),d=Vs.set(l[8],l[9],l[10]).length();this.determinant()<0&&(f=-f),e.x=l[12],e.y=l[13],e.z=l[14],wi.copy(this);const _=1/f,v=1/h,g=1/d;return wi.elements[0]*=_,wi.elements[1]*=_,wi.elements[2]*=_,wi.elements[4]*=v,wi.elements[5]*=v,wi.elements[6]*=v,wi.elements[8]*=g,wi.elements[9]*=g,wi.elements[10]*=g,i.setFromRotationMatrix(wi),s.x=f,s.y=h,s.z=d,this}makePerspective(e,i,s,l,f,h,d=ya){const p=this.elements,_=2*f/(i-e),v=2*f/(s-l),g=(i+e)/(i-e),S=(s+l)/(s-l);let M,b;if(d===ya)M=-(h+f)/(h-f),b=-2*h*f/(h-f);else if(d===Eu)M=-h/(h-f),b=-h*f/(h-f);else throw new Error("THREE.Matrix4.makePerspective(): Invalid coordinate system: "+d);return p[0]=_,p[4]=0,p[8]=g,p[12]=0,p[1]=0,p[5]=v,p[9]=S,p[13]=0,p[2]=0,p[6]=0,p[10]=M,p[14]=b,p[3]=0,p[7]=0,p[11]=-1,p[15]=0,this}makeOrthographic(e,i,s,l,f,h,d=ya){const p=this.elements,_=1/(i-e),v=1/(s-l),g=1/(h-f),S=(i+e)*_,M=(s+l)*v;let b,C;if(d===ya)b=(h+f)*g,C=-2*g;else if(d===Eu)b=f*g,C=-1*g;else throw new Error("THREE.Matrix4.makeOrthographic(): Invalid coordinate system: "+d);return p[0]=2*_,p[4]=0,p[8]=0,p[12]=-S,p[1]=0,p[5]=2*v,p[9]=0,p[13]=-M,p[2]=0,p[6]=0,p[10]=C,p[14]=-b,p[3]=0,p[7]=0,p[11]=0,p[15]=1,this}equals(e){const i=this.elements,s=e.elements;for(let l=0;l<16;l++)if(i[l]!==s[l])return!1;return!0}fromArray(e,i=0){for(let s=0;s<16;s++)this.elements[s]=e[s+i];return this}toArray(e=[],i=0){const s=this.elements;return e[i]=s[0],e[i+1]=s[1],e[i+2]=s[2],e[i+3]=s[3],e[i+4]=s[4],e[i+5]=s[5],e[i+6]=s[6],e[i+7]=s[7],e[i+8]=s[8],e[i+9]=s[9],e[i+10]=s[10],e[i+11]=s[11],e[i+12]=s[12],e[i+13]=s[13],e[i+14]=s[14],e[i+15]=s[15],e}}const Vs=new rt,wi=new We,kT=new rt(0,0,0),XT=new rt(1,1,1),ir=new rt,Jc=new rt,ri=new rt,Lv=new We,Ov=new _l;class Zi{constructor(e=0,i=0,s=0,l=Zi.DEFAULT_ORDER){this.isEuler=!0,this._x=e,this._y=i,this._z=s,this._order=l}get x(){return this._x}set x(e){this._x=e,this._onChangeCallback()}get y(){return this._y}set y(e){this._y=e,this._onChangeCallback()}get z(){return this._z}set z(e){this._z=e,this._onChangeCallback()}get order(){return this._order}set order(e){this._order=e,this._onChangeCallback()}set(e,i,s,l=this._order){return this._x=e,this._y=i,this._z=s,this._order=l,this._onChangeCallback(),this}clone(){return new this.constructor(this._x,this._y,this._z,this._order)}copy(e){return this._x=e._x,this._y=e._y,this._z=e._z,this._order=e._order,this._onChangeCallback(),this}setFromRotationMatrix(e,i=this._order,s=!0){const l=e.elements,f=l[0],h=l[4],d=l[8],p=l[1],_=l[5],v=l[9],g=l[2],S=l[6],M=l[10];switch(i){case"XYZ":this._y=Math.asin(qn(d,-1,1)),Math.abs(d)<.9999999?(this._x=Math.atan2(-v,M),this._z=Math.atan2(-h,f)):(this._x=Math.atan2(S,_),this._z=0);break;case"YXZ":this._x=Math.asin(-qn(v,-1,1)),Math.abs(v)<.9999999?(this._y=Math.atan2(d,M),this._z=Math.atan2(p,_)):(this._y=Math.atan2(-g,f),this._z=0);break;case"ZXY":this._x=Math.asin(qn(S,-1,1)),Math.abs(S)<.9999999?(this._y=Math.atan2(-g,M),this._z=Math.atan2(-h,_)):(this._y=0,this._z=Math.atan2(p,f));break;case"ZYX":this._y=Math.asin(-qn(g,-1,1)),Math.abs(g)<.9999999?(this._x=Math.atan2(S,M),this._z=Math.atan2(p,f)):(this._x=0,this._z=Math.atan2(-h,_));break;case"YZX":this._z=Math.asin(qn(p,-1,1)),Math.abs(p)<.9999999?(this._x=Math.atan2(-v,_),this._y=Math.atan2(-g,f)):(this._x=0,this._y=Math.atan2(d,M));break;case"XZY":this._z=Math.asin(-qn(h,-1,1)),Math.abs(h)<.9999999?(this._x=Math.atan2(S,_),this._y=Math.atan2(d,f)):(this._x=Math.atan2(-v,M),this._y=0);break;default:console.warn("THREE.Euler: .setFromRotationMatrix() encountered an unknown order: "+i)}return this._order=i,s===!0&&this._onChangeCallback(),this}setFromQuaternion(e,i,s){return Lv.makeRotationFromQuaternion(e),this.setFromRotationMatrix(Lv,i,s)}setFromVector3(e,i=this._order){return this.set(e.x,e.y,e.z,i)}reorder(e){return Ov.setFromEuler(this),this.setFromQuaternion(Ov,e)}equals(e){return e._x===this._x&&e._y===this._y&&e._z===this._z&&e._order===this._order}fromArray(e){return this._x=e[0],this._y=e[1],this._z=e[2],e[3]!==void 0&&(this._order=e[3]),this._onChangeCallback(),this}toArray(e=[],i=0){return e[i]=this._x,e[i+1]=this._y,e[i+2]=this._z,e[i+3]=this._order,e}_onChange(e){return this._onChangeCallback=e,this}_onChangeCallback(){}*[Symbol.iterator](){yield this._x,yield this._y,yield this._z,yield this._order}}Zi.DEFAULT_ORDER="XYZ";class Yp{constructor(){this.mask=1}set(e){this.mask=(1<<e|0)>>>0}enable(e){this.mask|=1<<e|0}enableAll(){this.mask=-1}toggle(e){this.mask^=1<<e|0}disable(e){this.mask&=~(1<<e|0)}disableAll(){this.mask=0}test(e){return(this.mask&e.mask)!==0}isEnabled(e){return(this.mask&(1<<e|0))!==0}}let qT=0;const Pv=new rt,ks=new _l,ma=new We,$c=new rt,cl=new rt,YT=new rt,WT=new _l,zv=new rt(1,0,0),Iv=new rt(0,1,0),Bv=new rt(0,0,1),Fv={type:"added"},jT={type:"removed"},Xs={type:"childadded",child:null},Rd={type:"childremoved",child:null};class Tn extends lo{constructor(){super(),this.isObject3D=!0,Object.defineProperty(this,"id",{value:qT++}),this.uuid=gl(),this.name="",this.type="Object3D",this.parent=null,this.children=[],this.up=Tn.DEFAULT_UP.clone();const e=new rt,i=new Zi,s=new _l,l=new rt(1,1,1);function f(){s.setFromEuler(i,!1)}function h(){i.setFromQuaternion(s,void 0,!1)}i._onChange(f),s._onChange(h),Object.defineProperties(this,{position:{configurable:!0,enumerable:!0,value:e},rotation:{configurable:!0,enumerable:!0,value:i},quaternion:{configurable:!0,enumerable:!0,value:s},scale:{configurable:!0,enumerable:!0,value:l},modelViewMatrix:{value:new We},normalMatrix:{value:new fe}}),this.matrix=new We,this.matrixWorld=new We,this.matrixAutoUpdate=Tn.DEFAULT_MATRIX_AUTO_UPDATE,this.matrixWorldAutoUpdate=Tn.DEFAULT_MATRIX_WORLD_AUTO_UPDATE,this.matrixWorldNeedsUpdate=!1,this.layers=new Yp,this.visible=!0,this.castShadow=!1,this.receiveShadow=!1,this.frustumCulled=!0,this.renderOrder=0,this.animations=[],this.userData={}}onBeforeShadow(){}onAfterShadow(){}onBeforeRender(){}onAfterRender(){}applyMatrix4(e){this.matrixAutoUpdate&&this.updateMatrix(),this.matrix.premultiply(e),this.matrix.decompose(this.position,this.quaternion,this.scale)}applyQuaternion(e){return this.quaternion.premultiply(e),this}setRotationFromAxisAngle(e,i){this.quaternion.setFromAxisAngle(e,i)}setRotationFromEuler(e){this.quaternion.setFromEuler(e,!0)}setRotationFromMatrix(e){this.quaternion.setFromRotationMatrix(e)}setRotationFromQuaternion(e){this.quaternion.copy(e)}rotateOnAxis(e,i){return ks.setFromAxisAngle(e,i),this.quaternion.multiply(ks),this}rotateOnWorldAxis(e,i){return ks.setFromAxisAngle(e,i),this.quaternion.premultiply(ks),this}rotateX(e){return this.rotateOnAxis(zv,e)}rotateY(e){return this.rotateOnAxis(Iv,e)}rotateZ(e){return this.rotateOnAxis(Bv,e)}translateOnAxis(e,i){return Pv.copy(e).applyQuaternion(this.quaternion),this.position.add(Pv.multiplyScalar(i)),this}translateX(e){return this.translateOnAxis(zv,e)}translateY(e){return this.translateOnAxis(Iv,e)}translateZ(e){return this.translateOnAxis(Bv,e)}localToWorld(e){return this.updateWorldMatrix(!0,!1),e.applyMatrix4(this.matrixWorld)}worldToLocal(e){return this.updateWorldMatrix(!0,!1),e.applyMatrix4(ma.copy(this.matrixWorld).invert())}lookAt(e,i,s){e.isVector3?$c.copy(e):$c.set(e,i,s);const l=this.parent;this.updateWorldMatrix(!0,!1),cl.setFromMatrixPosition(this.matrixWorld),this.isCamera||this.isLight?ma.lookAt(cl,$c,this.up):ma.lookAt($c,cl,this.up),this.quaternion.setFromRotationMatrix(ma),l&&(ma.extractRotation(l.matrixWorld),ks.setFromRotationMatrix(ma),this.quaternion.premultiply(ks.invert()))}add(e){if(arguments.length>1){for(let i=0;i<arguments.length;i++)this.add(arguments[i]);return this}return e===this?(console.error("THREE.Object3D.add: object can't be added as a child of itself.",e),this):(e&&e.isObject3D?(e.removeFromParent(),e.parent=this,this.children.push(e),e.dispatchEvent(Fv),Xs.child=e,this.dispatchEvent(Xs),Xs.child=null):console.error("THREE.Object3D.add: object not an instance of THREE.Object3D.",e),this)}remove(e){if(arguments.length>1){for(let s=0;s<arguments.length;s++)this.remove(arguments[s]);return this}const i=this.children.indexOf(e);return i!==-1&&(e.parent=null,this.children.splice(i,1),e.dispatchEvent(jT),Rd.child=e,this.dispatchEvent(Rd),Rd.child=null),this}removeFromParent(){const e=this.parent;return e!==null&&e.remove(this),this}clear(){return this.remove(...this.children)}attach(e){return this.updateWorldMatrix(!0,!1),ma.copy(this.matrixWorld).invert(),e.parent!==null&&(e.parent.updateWorldMatrix(!0,!1),ma.multiply(e.parent.matrixWorld)),e.applyMatrix4(ma),e.removeFromParent(),e.parent=this,this.children.push(e),e.updateWorldMatrix(!1,!0),e.dispatchEvent(Fv),Xs.child=e,this.dispatchEvent(Xs),Xs.child=null,this}getObjectById(e){return this.getObjectByProperty("id",e)}getObjectByName(e){return this.getObjectByProperty("name",e)}getObjectByProperty(e,i){if(this[e]===i)return this;for(let s=0,l=this.children.length;s<l;s++){const h=this.children[s].getObjectByProperty(e,i);if(h!==void 0)return h}}getObjectsByProperty(e,i,s=[]){this[e]===i&&s.push(this);const l=this.children;for(let f=0,h=l.length;f<h;f++)l[f].getObjectsByProperty(e,i,s);return s}getWorldPosition(e){return this.updateWorldMatrix(!0,!1),e.setFromMatrixPosition(this.matrixWorld)}getWorldQuaternion(e){return this.updateWorldMatrix(!0,!1),this.matrixWorld.decompose(cl,e,YT),e}getWorldScale(e){return this.updateWorldMatrix(!0,!1),this.matrixWorld.decompose(cl,WT,e),e}getWorldDirection(e){this.updateWorldMatrix(!0,!1);const i=this.matrixWorld.elements;return e.set(i[8],i[9],i[10]).normalize()}raycast(){}traverse(e){e(this);const i=this.children;for(let s=0,l=i.length;s<l;s++)i[s].traverse(e)}traverseVisible(e){if(this.visible===!1)return;e(this);const i=this.children;for(let s=0,l=i.length;s<l;s++)i[s].traverseVisible(e)}traverseAncestors(e){const i=this.parent;i!==null&&(e(i),i.traverseAncestors(e))}updateMatrix(){this.matrix.compose(this.position,this.quaternion,this.scale),this.matrixWorldNeedsUpdate=!0}updateMatrixWorld(e){this.matrixAutoUpdate&&this.updateMatrix(),(this.matrixWorldNeedsUpdate||e)&&(this.matrixWorldAutoUpdate===!0&&(this.parent===null?this.matrixWorld.copy(this.matrix):this.matrixWorld.multiplyMatrices(this.parent.matrixWorld,this.matrix)),this.matrixWorldNeedsUpdate=!1,e=!0);const i=this.children;for(let s=0,l=i.length;s<l;s++)i[s].updateMatrixWorld(e)}updateWorldMatrix(e,i){const s=this.parent;if(e===!0&&s!==null&&s.updateWorldMatrix(!0,!1),this.matrixAutoUpdate&&this.updateMatrix(),this.matrixWorldAutoUpdate===!0&&(this.parent===null?this.matrixWorld.copy(this.matrix):this.matrixWorld.multiplyMatrices(this.parent.matrixWorld,this.matrix)),i===!0){const l=this.children;for(let f=0,h=l.length;f<h;f++)l[f].updateWorldMatrix(!1,!0)}}toJSON(e){const i=e===void 0||typeof e=="string",s={};i&&(e={geometries:{},materials:{},textures:{},images:{},shapes:{},skeletons:{},animations:{},nodes:{}},s.metadata={version:4.6,type:"Object",generator:"Object3D.toJSON"});const l={};l.uuid=this.uuid,l.type=this.type,this.name!==""&&(l.name=this.name),this.castShadow===!0&&(l.castShadow=!0),this.receiveShadow===!0&&(l.receiveShadow=!0),this.visible===!1&&(l.visible=!1),this.frustumCulled===!1&&(l.frustumCulled=!1),this.renderOrder!==0&&(l.renderOrder=this.renderOrder),Object.keys(this.userData).length>0&&(l.userData=this.userData),l.layers=this.layers.mask,l.matrix=this.matrix.toArray(),l.up=this.up.toArray(),this.matrixAutoUpdate===!1&&(l.matrixAutoUpdate=!1),this.isInstancedMesh&&(l.type="InstancedMesh",l.count=this.count,l.instanceMatrix=this.instanceMatrix.toJSON(),this.instanceColor!==null&&(l.instanceColor=this.instanceColor.toJSON())),this.isBatchedMesh&&(l.type="BatchedMesh",l.perObjectFrustumCulled=this.perObjectFrustumCulled,l.sortObjects=this.sortObjects,l.drawRanges=this._drawRanges,l.reservedRanges=this._reservedRanges,l.visibility=this._visibility,l.active=this._active,l.bounds=this._bounds.map(d=>({boxInitialized:d.boxInitialized,boxMin:d.box.min.toArray(),boxMax:d.box.max.toArray(),sphereInitialized:d.sphereInitialized,sphereRadius:d.sphere.radius,sphereCenter:d.sphere.center.toArray()})),l.maxInstanceCount=this._maxInstanceCount,l.maxVertexCount=this._maxVertexCount,l.maxIndexCount=this._maxIndexCount,l.geometryInitialized=this._geometryInitialized,l.geometryCount=this._geometryCount,l.matricesTexture=this._matricesTexture.toJSON(e),this._colorsTexture!==null&&(l.colorsTexture=this._colorsTexture.toJSON(e)),this.boundingSphere!==null&&(l.boundingSphere={center:l.boundingSphere.center.toArray(),radius:l.boundingSphere.radius}),this.boundingBox!==null&&(l.boundingBox={min:l.boundingBox.min.toArray(),max:l.boundingBox.max.toArray()}));function f(d,p){return d[p.uuid]===void 0&&(d[p.uuid]=p.toJSON(e)),p.uuid}if(this.isScene)this.background&&(this.background.isColor?l.background=this.background.toJSON():this.background.isTexture&&(l.background=this.background.toJSON(e).uuid)),this.environment&&this.environment.isTexture&&this.environment.isRenderTargetTexture!==!0&&(l.environment=this.environment.toJSON(e).uuid);else if(this.isMesh||this.isLine||this.isPoints){l.geometry=f(e.geometries,this.geometry);const d=this.geometry.parameters;if(d!==void 0&&d.shapes!==void 0){const p=d.shapes;if(Array.isArray(p))for(let _=0,v=p.length;_<v;_++){const g=p[_];f(e.shapes,g)}else f(e.shapes,p)}}if(this.isSkinnedMesh&&(l.bindMode=this.bindMode,l.bindMatrix=this.bindMatrix.toArray(),this.skeleton!==void 0&&(f(e.skeletons,this.skeleton),l.skeleton=this.skeleton.uuid)),this.material!==void 0)if(Array.isArray(this.material)){const d=[];for(let p=0,_=this.material.length;p<_;p++)d.push(f(e.materials,this.material[p]));l.material=d}else l.material=f(e.materials,this.material);if(this.children.length>0){l.children=[];for(let d=0;d<this.children.length;d++)l.children.push(this.children[d].toJSON(e).object)}if(this.animations.length>0){l.animations=[];for(let d=0;d<this.animations.length;d++){const p=this.animations[d];l.animations.push(f(e.animations,p))}}if(i){const d=h(e.geometries),p=h(e.materials),_=h(e.textures),v=h(e.images),g=h(e.shapes),S=h(e.skeletons),M=h(e.animations),b=h(e.nodes);d.length>0&&(s.geometries=d),p.length>0&&(s.materials=p),_.length>0&&(s.textures=_),v.length>0&&(s.images=v),g.length>0&&(s.shapes=g),S.length>0&&(s.skeletons=S),M.length>0&&(s.animations=M),b.length>0&&(s.nodes=b)}return s.object=l,s;function h(d){const p=[];for(const _ in d){const v=d[_];delete v.metadata,p.push(v)}return p}}clone(e){return new this.constructor().copy(this,e)}copy(e,i=!0){if(this.name=e.name,this.up.copy(e.up),this.position.copy(e.position),this.rotation.order=e.rotation.order,this.quaternion.copy(e.quaternion),this.scale.copy(e.scale),this.matrix.copy(e.matrix),this.matrixWorld.copy(e.matrixWorld),this.matrixAutoUpdate=e.matrixAutoUpdate,this.matrixWorldAutoUpdate=e.matrixWorldAutoUpdate,this.matrixWorldNeedsUpdate=e.matrixWorldNeedsUpdate,this.layers.mask=e.layers.mask,this.visible=e.visible,this.castShadow=e.castShadow,this.receiveShadow=e.receiveShadow,this.frustumCulled=e.frustumCulled,this.renderOrder=e.renderOrder,this.animations=e.animations.slice(),this.userData=JSON.parse(JSON.stringify(e.userData)),i===!0)for(let s=0;s<e.children.length;s++){const l=e.children[s];this.add(l.clone())}return this}}Tn.DEFAULT_UP=new rt(0,1,0);Tn.DEFAULT_MATRIX_AUTO_UPDATE=!0;Tn.DEFAULT_MATRIX_WORLD_AUTO_UPDATE=!0;const Di=new rt,ga=new rt,Cd=new rt,_a=new rt,qs=new rt,Ys=new rt,Hv=new rt,wd=new rt,Dd=new rt,Ud=new rt,Nd=new Je,Ld=new Je,Od=new Je;class Ui{constructor(e=new rt,i=new rt,s=new rt){this.a=e,this.b=i,this.c=s}static getNormal(e,i,s,l){l.subVectors(s,i),Di.subVectors(e,i),l.cross(Di);const f=l.lengthSq();return f>0?l.multiplyScalar(1/Math.sqrt(f)):l.set(0,0,0)}static getBarycoord(e,i,s,l,f){Di.subVectors(l,i),ga.subVectors(s,i),Cd.subVectors(e,i);const h=Di.dot(Di),d=Di.dot(ga),p=Di.dot(Cd),_=ga.dot(ga),v=ga.dot(Cd),g=h*_-d*d;if(g===0)return f.set(0,0,0),null;const S=1/g,M=(_*p-d*v)*S,b=(h*v-d*p)*S;return f.set(1-M-b,b,M)}static containsPoint(e,i,s,l){return this.getBarycoord(e,i,s,l,_a)===null?!1:_a.x>=0&&_a.y>=0&&_a.x+_a.y<=1}static getInterpolation(e,i,s,l,f,h,d,p){return this.getBarycoord(e,i,s,l,_a)===null?(p.x=0,p.y=0,"z"in p&&(p.z=0),"w"in p&&(p.w=0),null):(p.setScalar(0),p.addScaledVector(f,_a.x),p.addScaledVector(h,_a.y),p.addScaledVector(d,_a.z),p)}static getInterpolatedAttribute(e,i,s,l,f,h){return Nd.setScalar(0),Ld.setScalar(0),Od.setScalar(0),Nd.fromBufferAttribute(e,i),Ld.fromBufferAttribute(e,s),Od.fromBufferAttribute(e,l),h.setScalar(0),h.addScaledVector(Nd,f.x),h.addScaledVector(Ld,f.y),h.addScaledVector(Od,f.z),h}static isFrontFacing(e,i,s,l){return Di.subVectors(s,i),ga.subVectors(e,i),Di.cross(ga).dot(l)<0}set(e,i,s){return this.a.copy(e),this.b.copy(i),this.c.copy(s),this}setFromPointsAndIndices(e,i,s,l){return this.a.copy(e[i]),this.b.copy(e[s]),this.c.copy(e[l]),this}setFromAttributeAndIndices(e,i,s,l){return this.a.fromBufferAttribute(e,i),this.b.fromBufferAttribute(e,s),this.c.fromBufferAttribute(e,l),this}clone(){return new this.constructor().copy(this)}copy(e){return this.a.copy(e.a),this.b.copy(e.b),this.c.copy(e.c),this}getArea(){return Di.subVectors(this.c,this.b),ga.subVectors(this.a,this.b),Di.cross(ga).length()*.5}getMidpoint(e){return e.addVectors(this.a,this.b).add(this.c).multiplyScalar(1/3)}getNormal(e){return Ui.getNormal(this.a,this.b,this.c,e)}getPlane(e){return e.setFromCoplanarPoints(this.a,this.b,this.c)}getBarycoord(e,i){return Ui.getBarycoord(e,this.a,this.b,this.c,i)}getInterpolation(e,i,s,l,f){return Ui.getInterpolation(e,this.a,this.b,this.c,i,s,l,f)}containsPoint(e){return Ui.containsPoint(e,this.a,this.b,this.c)}isFrontFacing(e){return Ui.isFrontFacing(this.a,this.b,this.c,e)}intersectsBox(e){return e.intersectsTriangle(this)}closestPointToPoint(e,i){const s=this.a,l=this.b,f=this.c;let h,d;qs.subVectors(l,s),Ys.subVectors(f,s),wd.subVectors(e,s);const p=qs.dot(wd),_=Ys.dot(wd);if(p<=0&&_<=0)return i.copy(s);Dd.subVectors(e,l);const v=qs.dot(Dd),g=Ys.dot(Dd);if(v>=0&&g<=v)return i.copy(l);const S=p*g-v*_;if(S<=0&&p>=0&&v<=0)return h=p/(p-v),i.copy(s).addScaledVector(qs,h);Ud.subVectors(e,f);const M=qs.dot(Ud),b=Ys.dot(Ud);if(b>=0&&M<=b)return i.copy(f);const C=M*_-p*b;if(C<=0&&_>=0&&b<=0)return d=_/(_-b),i.copy(s).addScaledVector(Ys,d);const y=v*b-M*g;if(y<=0&&g-v>=0&&M-b>=0)return Hv.subVectors(f,l),d=(g-v)/(g-v+(M-b)),i.copy(l).addScaledVector(Hv,d);const x=1/(y+C+S);return h=C*x,d=S*x,i.copy(s).addScaledVector(qs,h).addScaledVector(Ys,d)}equals(e){return e.a.equals(this.a)&&e.b.equals(this.b)&&e.c.equals(this.c)}}const Qx={aliceblue:15792383,antiquewhite:16444375,aqua:65535,aquamarine:8388564,azure:15794175,beige:16119260,bisque:16770244,black:0,blanchedalmond:16772045,blue:255,blueviolet:9055202,brown:10824234,burlywood:14596231,cadetblue:6266528,chartreuse:8388352,chocolate:13789470,coral:16744272,cornflowerblue:6591981,cornsilk:16775388,crimson:14423100,cyan:65535,darkblue:139,darkcyan:35723,darkgoldenrod:12092939,darkgray:11119017,darkgreen:25600,darkgrey:11119017,darkkhaki:12433259,darkmagenta:9109643,darkolivegreen:5597999,darkorange:16747520,darkorchid:10040012,darkred:9109504,darksalmon:15308410,darkseagreen:9419919,darkslateblue:4734347,darkslategray:3100495,darkslategrey:3100495,darkturquoise:52945,darkviolet:9699539,deeppink:16716947,deepskyblue:49151,dimgray:6908265,dimgrey:6908265,dodgerblue:2003199,firebrick:11674146,floralwhite:16775920,forestgreen:2263842,fuchsia:16711935,gainsboro:14474460,ghostwhite:16316671,gold:16766720,goldenrod:14329120,gray:8421504,green:32768,greenyellow:11403055,grey:8421504,honeydew:15794160,hotpink:16738740,indianred:13458524,indigo:4915330,ivory:16777200,khaki:15787660,lavender:15132410,lavenderblush:16773365,lawngreen:8190976,lemonchiffon:16775885,lightblue:11393254,lightcoral:15761536,lightcyan:14745599,lightgoldenrodyellow:16448210,lightgray:13882323,lightgreen:9498256,lightgrey:13882323,lightpink:16758465,lightsalmon:16752762,lightseagreen:2142890,lightskyblue:8900346,lightslategray:7833753,lightslategrey:7833753,lightsteelblue:11584734,lightyellow:16777184,lime:65280,limegreen:3329330,linen:16445670,magenta:16711935,maroon:8388608,mediumaquamarine:6737322,mediumblue:205,mediumorchid:12211667,mediumpurple:9662683,mediumseagreen:3978097,mediumslateblue:8087790,mediumspringgreen:64154,mediumturquoise:4772300,mediumvioletred:13047173,midnightblue:1644912,mintcream:16121850,mistyrose:16770273,moccasin:16770229,navajowhite:16768685,navy:128,oldlace:16643558,olive:8421376,olivedrab:7048739,orange:16753920,orangered:16729344,orchid:14315734,palegoldenrod:15657130,palegreen:10025880,paleturquoise:11529966,palevioletred:14381203,papayawhip:16773077,peachpuff:16767673,peru:13468991,pink:16761035,plum:14524637,powderblue:11591910,purple:8388736,rebeccapurple:6697881,red:16711680,rosybrown:12357519,royalblue:4286945,saddlebrown:9127187,salmon:16416882,sandybrown:16032864,seagreen:3050327,seashell:16774638,sienna:10506797,silver:12632256,skyblue:8900331,slateblue:6970061,slategray:7372944,slategrey:7372944,snow:16775930,springgreen:65407,steelblue:4620980,tan:13808780,teal:32896,thistle:14204888,tomato:16737095,turquoise:4251856,violet:15631086,wheat:16113331,white:16777215,whitesmoke:16119285,yellow:16776960,yellowgreen:10145074},ar={h:0,s:0,l:0},tu={h:0,s:0,l:0};function Pd(o,e,i){return i<0&&(i+=1),i>1&&(i-=1),i<1/6?o+(e-o)*6*i:i<1/2?e:i<2/3?o+(e-o)*6*(2/3-i):o}class Ee{constructor(e,i,s){return this.isColor=!0,this.r=1,this.g=1,this.b=1,this.set(e,i,s)}set(e,i,s){if(i===void 0&&s===void 0){const l=e;l&&l.isColor?this.copy(l):typeof l=="number"?this.setHex(l):typeof l=="string"&&this.setStyle(l)}else this.setRGB(e,i,s);return this}setScalar(e){return this.r=e,this.g=e,this.b=e,this}setHex(e,i=xi){return e=Math.floor(e),this.r=(e>>16&255)/255,this.g=(e>>8&255)/255,this.b=(e&255)/255,Ce.toWorkingColorSpace(this,i),this}setRGB(e,i,s,l=Ce.workingColorSpace){return this.r=e,this.g=i,this.b=s,Ce.toWorkingColorSpace(this,l),this}setHSL(e,i,s,l=Ce.workingColorSpace){if(e=NT(e,1),i=qn(i,0,1),s=qn(s,0,1),i===0)this.r=this.g=this.b=s;else{const f=s<=.5?s*(1+i):s+i-s*i,h=2*s-f;this.r=Pd(h,f,e+1/3),this.g=Pd(h,f,e),this.b=Pd(h,f,e-1/3)}return Ce.toWorkingColorSpace(this,l),this}setStyle(e,i=xi){function s(f){f!==void 0&&parseFloat(f)<1&&console.warn("THREE.Color: Alpha component of "+e+" will be ignored.")}let l;if(l=/^(\w+)\(([^\)]*)\)/.exec(e)){let f;const h=l[1],d=l[2];switch(h){case"rgb":case"rgba":if(f=/^\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*(\d*\.?\d+)\s*)?$/.exec(d))return s(f[4]),this.setRGB(Math.min(255,parseInt(f[1],10))/255,Math.min(255,parseInt(f[2],10))/255,Math.min(255,parseInt(f[3],10))/255,i);if(f=/^\s*(\d+)\%\s*,\s*(\d+)\%\s*,\s*(\d+)\%\s*(?:,\s*(\d*\.?\d+)\s*)?$/.exec(d))return s(f[4]),this.setRGB(Math.min(100,parseInt(f[1],10))/100,Math.min(100,parseInt(f[2],10))/100,Math.min(100,parseInt(f[3],10))/100,i);break;case"hsl":case"hsla":if(f=/^\s*(\d*\.?\d+)\s*,\s*(\d*\.?\d+)\%\s*,\s*(\d*\.?\d+)\%\s*(?:,\s*(\d*\.?\d+)\s*)?$/.exec(d))return s(f[4]),this.setHSL(parseFloat(f[1])/360,parseFloat(f[2])/100,parseFloat(f[3])/100,i);break;default:console.warn("THREE.Color: Unknown color model "+e)}}else if(l=/^\#([A-Fa-f\d]+)$/.exec(e)){const f=l[1],h=f.length;if(h===3)return this.setRGB(parseInt(f.charAt(0),16)/15,parseInt(f.charAt(1),16)/15,parseInt(f.charAt(2),16)/15,i);if(h===6)return this.setHex(parseInt(f,16),i);console.warn("THREE.Color: Invalid hex color "+e)}else if(e&&e.length>0)return this.setColorName(e,i);return this}setColorName(e,i=xi){const s=Qx[e.toLowerCase()];return s!==void 0?this.setHex(s,i):console.warn("THREE.Color: Unknown color "+e),this}clone(){return new this.constructor(this.r,this.g,this.b)}copy(e){return this.r=e.r,this.g=e.g,this.b=e.b,this}copySRGBToLinear(e){return this.r=Ma(e.r),this.g=Ma(e.g),this.b=Ma(e.b),this}copyLinearToSRGB(e){return this.r=to(e.r),this.g=to(e.g),this.b=to(e.b),this}convertSRGBToLinear(){return this.copySRGBToLinear(this),this}convertLinearToSRGB(){return this.copyLinearToSRGB(this),this}getHex(e=xi){return Ce.fromWorkingColorSpace(Dn.copy(this),e),Math.round(qn(Dn.r*255,0,255))*65536+Math.round(qn(Dn.g*255,0,255))*256+Math.round(qn(Dn.b*255,0,255))}getHexString(e=xi){return("000000"+this.getHex(e).toString(16)).slice(-6)}getHSL(e,i=Ce.workingColorSpace){Ce.fromWorkingColorSpace(Dn.copy(this),i);const s=Dn.r,l=Dn.g,f=Dn.b,h=Math.max(s,l,f),d=Math.min(s,l,f);let p,_;const v=(d+h)/2;if(d===h)p=0,_=0;else{const g=h-d;switch(_=v<=.5?g/(h+d):g/(2-h-d),h){case s:p=(l-f)/g+(l<f?6:0);break;case l:p=(f-s)/g+2;break;case f:p=(s-l)/g+4;break}p/=6}return e.h=p,e.s=_,e.l=v,e}getRGB(e,i=Ce.workingColorSpace){return Ce.fromWorkingColorSpace(Dn.copy(this),i),e.r=Dn.r,e.g=Dn.g,e.b=Dn.b,e}getStyle(e=xi){Ce.fromWorkingColorSpace(Dn.copy(this),e);const i=Dn.r,s=Dn.g,l=Dn.b;return e!==xi?`color(${e} ${i.toFixed(3)} ${s.toFixed(3)} ${l.toFixed(3)})`:`rgb(${Math.round(i*255)},${Math.round(s*255)},${Math.round(l*255)})`}offsetHSL(e,i,s){return this.getHSL(ar),this.setHSL(ar.h+e,ar.s+i,ar.l+s)}add(e){return this.r+=e.r,this.g+=e.g,this.b+=e.b,this}addColors(e,i){return this.r=e.r+i.r,this.g=e.g+i.g,this.b=e.b+i.b,this}addScalar(e){return this.r+=e,this.g+=e,this.b+=e,this}sub(e){return this.r=Math.max(0,this.r-e.r),this.g=Math.max(0,this.g-e.g),this.b=Math.max(0,this.b-e.b),this}multiply(e){return this.r*=e.r,this.g*=e.g,this.b*=e.b,this}multiplyScalar(e){return this.r*=e,this.g*=e,this.b*=e,this}lerp(e,i){return this.r+=(e.r-this.r)*i,this.g+=(e.g-this.g)*i,this.b+=(e.b-this.b)*i,this}lerpColors(e,i,s){return this.r=e.r+(i.r-e.r)*s,this.g=e.g+(i.g-e.g)*s,this.b=e.b+(i.b-e.b)*s,this}lerpHSL(e,i){this.getHSL(ar),e.getHSL(tu);const s=vd(ar.h,tu.h,i),l=vd(ar.s,tu.s,i),f=vd(ar.l,tu.l,i);return this.setHSL(s,l,f),this}setFromVector3(e){return this.r=e.x,this.g=e.y,this.b=e.z,this}applyMatrix3(e){const i=this.r,s=this.g,l=this.b,f=e.elements;return this.r=f[0]*i+f[3]*s+f[6]*l,this.g=f[1]*i+f[4]*s+f[7]*l,this.b=f[2]*i+f[5]*s+f[8]*l,this}equals(e){return e.r===this.r&&e.g===this.g&&e.b===this.b}fromArray(e,i=0){return this.r=e[i],this.g=e[i+1],this.b=e[i+2],this}toArray(e=[],i=0){return e[i]=this.r,e[i+1]=this.g,e[i+2]=this.b,e}fromBufferAttribute(e,i){return this.r=e.getX(i),this.g=e.getY(i),this.b=e.getZ(i),this}toJSON(){return this.getHex()}*[Symbol.iterator](){yield this.r,yield this.g,yield this.b}}const Dn=new Ee;Ee.NAMES=Qx;let ZT=0;class co extends lo{static get type(){return"Material"}get type(){return this.constructor.type}set type(e){}constructor(){super(),this.isMaterial=!0,Object.defineProperty(this,"id",{value:ZT++}),this.uuid=gl(),this.name="",this.blending=Js,this.side=hr,this.vertexColors=!1,this.opacity=1,this.transparent=!1,this.alphaHash=!1,this.blendSrc=Zd,this.blendDst=Kd,this.blendEquation=qr,this.blendSrcAlpha=null,this.blendDstAlpha=null,this.blendEquationAlpha=null,this.blendColor=new Ee(0,0,0),this.blendAlpha=0,this.depthFunc=eo,this.depthTest=!0,this.depthWrite=!0,this.stencilWriteMask=255,this.stencilFunc=Ev,this.stencilRef=0,this.stencilFuncMask=255,this.stencilFail=Is,this.stencilZFail=Is,this.stencilZPass=Is,this.stencilWrite=!1,this.clippingPlanes=null,this.clipIntersection=!1,this.clipShadows=!1,this.shadowSide=null,this.colorWrite=!0,this.precision=null,this.polygonOffset=!1,this.polygonOffsetFactor=0,this.polygonOffsetUnits=0,this.dithering=!1,this.alphaToCoverage=!1,this.premultipliedAlpha=!1,this.forceSinglePass=!1,this.visible=!0,this.toneMapped=!0,this.userData={},this.version=0,this._alphaTest=0}get alphaTest(){return this._alphaTest}set alphaTest(e){this._alphaTest>0!=e>0&&this.version++,this._alphaTest=e}onBeforeRender(){}onBeforeCompile(){}customProgramCacheKey(){return this.onBeforeCompile.toString()}setValues(e){if(e!==void 0)for(const i in e){const s=e[i];if(s===void 0){console.warn(`THREE.Material: parameter '${i}' has value of undefined.`);continue}const l=this[i];if(l===void 0){console.warn(`THREE.Material: '${i}' is not a property of THREE.${this.type}.`);continue}l&&l.isColor?l.set(s):l&&l.isVector3&&s&&s.isVector3?l.copy(s):this[i]=s}}toJSON(e){const i=e===void 0||typeof e=="string";i&&(e={textures:{},images:{}});const s={metadata:{version:4.6,type:"Material",generator:"Material.toJSON"}};s.uuid=this.uuid,s.type=this.type,this.name!==""&&(s.name=this.name),this.color&&this.color.isColor&&(s.color=this.color.getHex()),this.roughness!==void 0&&(s.roughness=this.roughness),this.metalness!==void 0&&(s.metalness=this.metalness),this.sheen!==void 0&&(s.sheen=this.sheen),this.sheenColor&&this.sheenColor.isColor&&(s.sheenColor=this.sheenColor.getHex()),this.sheenRoughness!==void 0&&(s.sheenRoughness=this.sheenRoughness),this.emissive&&this.emissive.isColor&&(s.emissive=this.emissive.getHex()),this.emissiveIntensity!==void 0&&this.emissiveIntensity!==1&&(s.emissiveIntensity=this.emissiveIntensity),this.specular&&this.specular.isColor&&(s.specular=this.specular.getHex()),this.specularIntensity!==void 0&&(s.specularIntensity=this.specularIntensity),this.specularColor&&this.specularColor.isColor&&(s.specularColor=this.specularColor.getHex()),this.shininess!==void 0&&(s.shininess=this.shininess),this.clearcoat!==void 0&&(s.clearcoat=this.clearcoat),this.clearcoatRoughness!==void 0&&(s.clearcoatRoughness=this.clearcoatRoughness),this.clearcoatMap&&this.clearcoatMap.isTexture&&(s.clearcoatMap=this.clearcoatMap.toJSON(e).uuid),this.clearcoatRoughnessMap&&this.clearcoatRoughnessMap.isTexture&&(s.clearcoatRoughnessMap=this.clearcoatRoughnessMap.toJSON(e).uuid),this.clearcoatNormalMap&&this.clearcoatNormalMap.isTexture&&(s.clearcoatNormalMap=this.clearcoatNormalMap.toJSON(e).uuid,s.clearcoatNormalScale=this.clearcoatNormalScale.toArray()),this.dispersion!==void 0&&(s.dispersion=this.dispersion),this.iridescence!==void 0&&(s.iridescence=this.iridescence),this.iridescenceIOR!==void 0&&(s.iridescenceIOR=this.iridescenceIOR),this.iridescenceThicknessRange!==void 0&&(s.iridescenceThicknessRange=this.iridescenceThicknessRange),this.iridescenceMap&&this.iridescenceMap.isTexture&&(s.iridescenceMap=this.iridescenceMap.toJSON(e).uuid),this.iridescenceThicknessMap&&this.iridescenceThicknessMap.isTexture&&(s.iridescenceThicknessMap=this.iridescenceThicknessMap.toJSON(e).uuid),this.anisotropy!==void 0&&(s.anisotropy=this.anisotropy),this.anisotropyRotation!==void 0&&(s.anisotropyRotation=this.anisotropyRotation),this.anisotropyMap&&this.anisotropyMap.isTexture&&(s.anisotropyMap=this.anisotropyMap.toJSON(e).uuid),this.map&&this.map.isTexture&&(s.map=this.map.toJSON(e).uuid),this.matcap&&this.matcap.isTexture&&(s.matcap=this.matcap.toJSON(e).uuid),this.alphaMap&&this.alphaMap.isTexture&&(s.alphaMap=this.alphaMap.toJSON(e).uuid),this.lightMap&&this.lightMap.isTexture&&(s.lightMap=this.lightMap.toJSON(e).uuid,s.lightMapIntensity=this.lightMapIntensity),this.aoMap&&this.aoMap.isTexture&&(s.aoMap=this.aoMap.toJSON(e).uuid,s.aoMapIntensity=this.aoMapIntensity),this.bumpMap&&this.bumpMap.isTexture&&(s.bumpMap=this.bumpMap.toJSON(e).uuid,s.bumpScale=this.bumpScale),this.normalMap&&this.normalMap.isTexture&&(s.normalMap=this.normalMap.toJSON(e).uuid,s.normalMapType=this.normalMapType,s.normalScale=this.normalScale.toArray()),this.displacementMap&&this.displacementMap.isTexture&&(s.displacementMap=this.displacementMap.toJSON(e).uuid,s.displacementScale=this.displacementScale,s.displacementBias=this.displacementBias),this.roughnessMap&&this.roughnessMap.isTexture&&(s.roughnessMap=this.roughnessMap.toJSON(e).uuid),this.metalnessMap&&this.metalnessMap.isTexture&&(s.metalnessMap=this.metalnessMap.toJSON(e).uuid),this.emissiveMap&&this.emissiveMap.isTexture&&(s.emissiveMap=this.emissiveMap.toJSON(e).uuid),this.specularMap&&this.specularMap.isTexture&&(s.specularMap=this.specularMap.toJSON(e).uuid),this.specularIntensityMap&&this.specularIntensityMap.isTexture&&(s.specularIntensityMap=this.specularIntensityMap.toJSON(e).uuid),this.specularColorMap&&this.specularColorMap.isTexture&&(s.specularColorMap=this.specularColorMap.toJSON(e).uuid),this.envMap&&this.envMap.isTexture&&(s.envMap=this.envMap.toJSON(e).uuid,this.combine!==void 0&&(s.combine=this.combine)),this.envMapRotation!==void 0&&(s.envMapRotation=this.envMapRotation.toArray()),this.envMapIntensity!==void 0&&(s.envMapIntensity=this.envMapIntensity),this.reflectivity!==void 0&&(s.reflectivity=this.reflectivity),this.refractionRatio!==void 0&&(s.refractionRatio=this.refractionRatio),this.gradientMap&&this.gradientMap.isTexture&&(s.gradientMap=this.gradientMap.toJSON(e).uuid),this.transmission!==void 0&&(s.transmission=this.transmission),this.transmissionMap&&this.transmissionMap.isTexture&&(s.transmissionMap=this.transmissionMap.toJSON(e).uuid),this.thickness!==void 0&&(s.thickness=this.thickness),this.thicknessMap&&this.thicknessMap.isTexture&&(s.thicknessMap=this.thicknessMap.toJSON(e).uuid),this.attenuationDistance!==void 0&&this.attenuationDistance!==1/0&&(s.attenuationDistance=this.attenuationDistance),this.attenuationColor!==void 0&&(s.attenuationColor=this.attenuationColor.getHex()),this.size!==void 0&&(s.size=this.size),this.shadowSide!==null&&(s.shadowSide=this.shadowSide),this.sizeAttenuation!==void 0&&(s.sizeAttenuation=this.sizeAttenuation),this.blending!==Js&&(s.blending=this.blending),this.side!==hr&&(s.side=this.side),this.vertexColors===!0&&(s.vertexColors=!0),this.opacity<1&&(s.opacity=this.opacity),this.transparent===!0&&(s.transparent=!0),this.blendSrc!==Zd&&(s.blendSrc=this.blendSrc),this.blendDst!==Kd&&(s.blendDst=this.blendDst),this.blendEquation!==qr&&(s.blendEquation=this.blendEquation),this.blendSrcAlpha!==null&&(s.blendSrcAlpha=this.blendSrcAlpha),this.blendDstAlpha!==null&&(s.blendDstAlpha=this.blendDstAlpha),this.blendEquationAlpha!==null&&(s.blendEquationAlpha=this.blendEquationAlpha),this.blendColor&&this.blendColor.isColor&&(s.blendColor=this.blendColor.getHex()),this.blendAlpha!==0&&(s.blendAlpha=this.blendAlpha),this.depthFunc!==eo&&(s.depthFunc=this.depthFunc),this.depthTest===!1&&(s.depthTest=this.depthTest),this.depthWrite===!1&&(s.depthWrite=this.depthWrite),this.colorWrite===!1&&(s.colorWrite=this.colorWrite),this.stencilWriteMask!==255&&(s.stencilWriteMask=this.stencilWriteMask),this.stencilFunc!==Ev&&(s.stencilFunc=this.stencilFunc),this.stencilRef!==0&&(s.stencilRef=this.stencilRef),this.stencilFuncMask!==255&&(s.stencilFuncMask=this.stencilFuncMask),this.stencilFail!==Is&&(s.stencilFail=this.stencilFail),this.stencilZFail!==Is&&(s.stencilZFail=this.stencilZFail),this.stencilZPass!==Is&&(s.stencilZPass=this.stencilZPass),this.stencilWrite===!0&&(s.stencilWrite=this.stencilWrite),this.rotation!==void 0&&this.rotation!==0&&(s.rotation=this.rotation),this.polygonOffset===!0&&(s.polygonOffset=!0),this.polygonOffsetFactor!==0&&(s.polygonOffsetFactor=this.polygonOffsetFactor),this.polygonOffsetUnits!==0&&(s.polygonOffsetUnits=this.polygonOffsetUnits),this.linewidth!==void 0&&this.linewidth!==1&&(s.linewidth=this.linewidth),this.dashSize!==void 0&&(s.dashSize=this.dashSize),this.gapSize!==void 0&&(s.gapSize=this.gapSize),this.scale!==void 0&&(s.scale=this.scale),this.dithering===!0&&(s.dithering=!0),this.alphaTest>0&&(s.alphaTest=this.alphaTest),this.alphaHash===!0&&(s.alphaHash=!0),this.alphaToCoverage===!0&&(s.alphaToCoverage=!0),this.premultipliedAlpha===!0&&(s.premultipliedAlpha=!0),this.forceSinglePass===!0&&(s.forceSinglePass=!0),this.wireframe===!0&&(s.wireframe=!0),this.wireframeLinewidth>1&&(s.wireframeLinewidth=this.wireframeLinewidth),this.wireframeLinecap!=="round"&&(s.wireframeLinecap=this.wireframeLinecap),this.wireframeLinejoin!=="round"&&(s.wireframeLinejoin=this.wireframeLinejoin),this.flatShading===!0&&(s.flatShading=!0),this.visible===!1&&(s.visible=!1),this.toneMapped===!1&&(s.toneMapped=!1),this.fog===!1&&(s.fog=!1),Object.keys(this.userData).length>0&&(s.userData=this.userData);function l(f){const h=[];for(const d in f){const p=f[d];delete p.metadata,h.push(p)}return h}if(i){const f=l(e.textures),h=l(e.images);f.length>0&&(s.textures=f),h.length>0&&(s.images=h)}return s}clone(){return new this.constructor().copy(this)}copy(e){this.name=e.name,this.blending=e.blending,this.side=e.side,this.vertexColors=e.vertexColors,this.opacity=e.opacity,this.transparent=e.transparent,this.blendSrc=e.blendSrc,this.blendDst=e.blendDst,this.blendEquation=e.blendEquation,this.blendSrcAlpha=e.blendSrcAlpha,this.blendDstAlpha=e.blendDstAlpha,this.blendEquationAlpha=e.blendEquationAlpha,this.blendColor.copy(e.blendColor),this.blendAlpha=e.blendAlpha,this.depthFunc=e.depthFunc,this.depthTest=e.depthTest,this.depthWrite=e.depthWrite,this.stencilWriteMask=e.stencilWriteMask,this.stencilFunc=e.stencilFunc,this.stencilRef=e.stencilRef,this.stencilFuncMask=e.stencilFuncMask,this.stencilFail=e.stencilFail,this.stencilZFail=e.stencilZFail,this.stencilZPass=e.stencilZPass,this.stencilWrite=e.stencilWrite;const i=e.clippingPlanes;let s=null;if(i!==null){const l=i.length;s=new Array(l);for(let f=0;f!==l;++f)s[f]=i[f].clone()}return this.clippingPlanes=s,this.clipIntersection=e.clipIntersection,this.clipShadows=e.clipShadows,this.shadowSide=e.shadowSide,this.colorWrite=e.colorWrite,this.precision=e.precision,this.polygonOffset=e.polygonOffset,this.polygonOffsetFactor=e.polygonOffsetFactor,this.polygonOffsetUnits=e.polygonOffsetUnits,this.dithering=e.dithering,this.alphaTest=e.alphaTest,this.alphaHash=e.alphaHash,this.alphaToCoverage=e.alphaToCoverage,this.premultipliedAlpha=e.premultipliedAlpha,this.forceSinglePass=e.forceSinglePass,this.visible=e.visible,this.toneMapped=e.toneMapped,this.userData=JSON.parse(JSON.stringify(e.userData)),this}dispose(){this.dispatchEvent({type:"dispose"})}set needsUpdate(e){e===!0&&this.version++}onBuild(){console.warn("Material: onBuild() has been removed.")}}class Jx extends co{static get type(){return"MeshBasicMaterial"}constructor(e){super(),this.isMeshBasicMaterial=!0,this.color=new Ee(16777215),this.map=null,this.lightMap=null,this.lightMapIntensity=1,this.aoMap=null,this.aoMapIntensity=1,this.specularMap=null,this.alphaMap=null,this.envMap=null,this.envMapRotation=new Zi,this.combine=Ox,this.reflectivity=1,this.refractionRatio=.98,this.wireframe=!1,this.wireframeLinewidth=1,this.wireframeLinecap="round",this.wireframeLinejoin="round",this.fog=!0,this.setValues(e)}copy(e){return super.copy(e),this.color.copy(e.color),this.map=e.map,this.lightMap=e.lightMap,this.lightMapIntensity=e.lightMapIntensity,this.aoMap=e.aoMap,this.aoMapIntensity=e.aoMapIntensity,this.specularMap=e.specularMap,this.alphaMap=e.alphaMap,this.envMap=e.envMap,this.envMapRotation.copy(e.envMapRotation),this.combine=e.combine,this.reflectivity=e.reflectivity,this.refractionRatio=e.refractionRatio,this.wireframe=e.wireframe,this.wireframeLinewidth=e.wireframeLinewidth,this.wireframeLinecap=e.wireframeLinecap,this.wireframeLinejoin=e.wireframeLinejoin,this.fog=e.fog,this}}const sn=new rt,eu=new Ue;class oi{constructor(e,i,s=!1){if(Array.isArray(e))throw new TypeError("THREE.BufferAttribute: array should be a Typed Array.");this.isBufferAttribute=!0,this.name="",this.array=e,this.itemSize=i,this.count=e!==void 0?e.length/i:0,this.normalized=s,this.usage=Tv,this.updateRanges=[],this.gpuType=Sa,this.version=0}onUploadCallback(){}set needsUpdate(e){e===!0&&this.version++}setUsage(e){return this.usage=e,this}addUpdateRange(e,i){this.updateRanges.push({start:e,count:i})}clearUpdateRanges(){this.updateRanges.length=0}copy(e){return this.name=e.name,this.array=new e.array.constructor(e.array),this.itemSize=e.itemSize,this.count=e.count,this.normalized=e.normalized,this.usage=e.usage,this.gpuType=e.gpuType,this}copyAt(e,i,s){e*=this.itemSize,s*=i.itemSize;for(let l=0,f=this.itemSize;l<f;l++)this.array[e+l]=i.array[s+l];return this}copyArray(e){return this.array.set(e),this}applyMatrix3(e){if(this.itemSize===2)for(let i=0,s=this.count;i<s;i++)eu.fromBufferAttribute(this,i),eu.applyMatrix3(e),this.setXY(i,eu.x,eu.y);else if(this.itemSize===3)for(let i=0,s=this.count;i<s;i++)sn.fromBufferAttribute(this,i),sn.applyMatrix3(e),this.setXYZ(i,sn.x,sn.y,sn.z);return this}applyMatrix4(e){for(let i=0,s=this.count;i<s;i++)sn.fromBufferAttribute(this,i),sn.applyMatrix4(e),this.setXYZ(i,sn.x,sn.y,sn.z);return this}applyNormalMatrix(e){for(let i=0,s=this.count;i<s;i++)sn.fromBufferAttribute(this,i),sn.applyNormalMatrix(e),this.setXYZ(i,sn.x,sn.y,sn.z);return this}transformDirection(e){for(let i=0,s=this.count;i<s;i++)sn.fromBufferAttribute(this,i),sn.transformDirection(e),this.setXYZ(i,sn.x,sn.y,sn.z);return this}set(e,i=0){return this.array.set(e,i),this}getComponent(e,i){let s=this.array[e*this.itemSize+i];return this.normalized&&(s=sl(s,this.array)),s}setComponent(e,i,s){return this.normalized&&(s=Xn(s,this.array)),this.array[e*this.itemSize+i]=s,this}getX(e){let i=this.array[e*this.itemSize];return this.normalized&&(i=sl(i,this.array)),i}setX(e,i){return this.normalized&&(i=Xn(i,this.array)),this.array[e*this.itemSize]=i,this}getY(e){let i=this.array[e*this.itemSize+1];return this.normalized&&(i=sl(i,this.array)),i}setY(e,i){return this.normalized&&(i=Xn(i,this.array)),this.array[e*this.itemSize+1]=i,this}getZ(e){let i=this.array[e*this.itemSize+2];return this.normalized&&(i=sl(i,this.array)),i}setZ(e,i){return this.normalized&&(i=Xn(i,this.array)),this.array[e*this.itemSize+2]=i,this}getW(e){let i=this.array[e*this.itemSize+3];return this.normalized&&(i=sl(i,this.array)),i}setW(e,i){return this.normalized&&(i=Xn(i,this.array)),this.array[e*this.itemSize+3]=i,this}setXY(e,i,s){return e*=this.itemSize,this.normalized&&(i=Xn(i,this.array),s=Xn(s,this.array)),this.array[e+0]=i,this.array[e+1]=s,this}setXYZ(e,i,s,l){return e*=this.itemSize,this.normalized&&(i=Xn(i,this.array),s=Xn(s,this.array),l=Xn(l,this.array)),this.array[e+0]=i,this.array[e+1]=s,this.array[e+2]=l,this}setXYZW(e,i,s,l,f){return e*=this.itemSize,this.normalized&&(i=Xn(i,this.array),s=Xn(s,this.array),l=Xn(l,this.array),f=Xn(f,this.array)),this.array[e+0]=i,this.array[e+1]=s,this.array[e+2]=l,this.array[e+3]=f,this}onUpload(e){return this.onUploadCallback=e,this}clone(){return new this.constructor(this.array,this.itemSize).copy(this)}toJSON(){const e={itemSize:this.itemSize,type:this.array.constructor.name,array:Array.from(this.array),normalized:this.normalized};return this.name!==""&&(e.name=this.name),this.usage!==Tv&&(e.usage=this.usage),e}}class $x extends oi{constructor(e,i,s){super(new Uint16Array(e),i,s)}}class Wp extends oi{constructor(e,i,s){super(new Uint32Array(e),i,s)}}class jn extends oi{constructor(e,i,s){super(new Float32Array(e),i,s)}}let KT=0;const vi=new We,zd=new Tn,Ws=new rt,si=new vl,ul=new vl,_n=new rt;class yi extends lo{constructor(){super(),this.isBufferGeometry=!0,Object.defineProperty(this,"id",{value:KT++}),this.uuid=gl(),this.name="",this.type="BufferGeometry",this.index=null,this.indirect=null,this.attributes={},this.morphAttributes={},this.morphTargetsRelative=!1,this.groups=[],this.boundingBox=null,this.boundingSphere=null,this.drawRange={start:0,count:1/0},this.userData={}}getIndex(){return this.index}setIndex(e){return Array.isArray(e)?this.index=new(jx(e)?Wp:$x)(e,1):this.index=e,this}setIndirect(e){return this.indirect=e,this}getIndirect(){return this.indirect}getAttribute(e){return this.attributes[e]}setAttribute(e,i){return this.attributes[e]=i,this}deleteAttribute(e){return delete this.attributes[e],this}hasAttribute(e){return this.attributes[e]!==void 0}addGroup(e,i,s=0){this.groups.push({start:e,count:i,materialIndex:s})}clearGroups(){this.groups=[]}setDrawRange(e,i){this.drawRange.start=e,this.drawRange.count=i}applyMatrix4(e){const i=this.attributes.position;i!==void 0&&(i.applyMatrix4(e),i.needsUpdate=!0);const s=this.attributes.normal;if(s!==void 0){const f=new fe().getNormalMatrix(e);s.applyNormalMatrix(f),s.needsUpdate=!0}const l=this.attributes.tangent;return l!==void 0&&(l.transformDirection(e),l.needsUpdate=!0),this.boundingBox!==null&&this.computeBoundingBox(),this.boundingSphere!==null&&this.computeBoundingSphere(),this}applyQuaternion(e){return vi.makeRotationFromQuaternion(e),this.applyMatrix4(vi),this}rotateX(e){return vi.makeRotationX(e),this.applyMatrix4(vi),this}rotateY(e){return vi.makeRotationY(e),this.applyMatrix4(vi),this}rotateZ(e){return vi.makeRotationZ(e),this.applyMatrix4(vi),this}translate(e,i,s){return vi.makeTranslation(e,i,s),this.applyMatrix4(vi),this}scale(e,i,s){return vi.makeScale(e,i,s),this.applyMatrix4(vi),this}lookAt(e){return zd.lookAt(e),zd.updateMatrix(),this.applyMatrix4(zd.matrix),this}center(){return this.computeBoundingBox(),this.boundingBox.getCenter(Ws).negate(),this.translate(Ws.x,Ws.y,Ws.z),this}setFromPoints(e){const i=this.getAttribute("position");if(i===void 0){const s=[];for(let l=0,f=e.length;l<f;l++){const h=e[l];s.push(h.x,h.y,h.z||0)}this.setAttribute("position",new jn(s,3))}else{for(let s=0,l=i.count;s<l;s++){const f=e[s];i.setXYZ(s,f.x,f.y,f.z||0)}e.length>i.count&&console.warn("THREE.BufferGeometry: Buffer size too small for points data. Use .dispose() and create a new geometry."),i.needsUpdate=!0}return this}computeBoundingBox(){this.boundingBox===null&&(this.boundingBox=new vl);const e=this.attributes.position,i=this.morphAttributes.position;if(e&&e.isGLBufferAttribute){console.error("THREE.BufferGeometry.computeBoundingBox(): GLBufferAttribute requires a manual bounding box.",this),this.boundingBox.set(new rt(-1/0,-1/0,-1/0),new rt(1/0,1/0,1/0));return}if(e!==void 0){if(this.boundingBox.setFromBufferAttribute(e),i)for(let s=0,l=i.length;s<l;s++){const f=i[s];si.setFromBufferAttribute(f),this.morphTargetsRelative?(_n.addVectors(this.boundingBox.min,si.min),this.boundingBox.expandByPoint(_n),_n.addVectors(this.boundingBox.max,si.max),this.boundingBox.expandByPoint(_n)):(this.boundingBox.expandByPoint(si.min),this.boundingBox.expandByPoint(si.max))}}else this.boundingBox.makeEmpty();(isNaN(this.boundingBox.min.x)||isNaN(this.boundingBox.min.y)||isNaN(this.boundingBox.min.z))&&console.error('THREE.BufferGeometry.computeBoundingBox(): Computed min/max have NaN values. The "position" attribute is likely to have NaN values.',this)}computeBoundingSphere(){this.boundingSphere===null&&(this.boundingSphere=new wu);const e=this.attributes.position,i=this.morphAttributes.position;if(e&&e.isGLBufferAttribute){console.error("THREE.BufferGeometry.computeBoundingSphere(): GLBufferAttribute requires a manual bounding sphere.",this),this.boundingSphere.set(new rt,1/0);return}if(e){const s=this.boundingSphere.center;if(si.setFromBufferAttribute(e),i)for(let f=0,h=i.length;f<h;f++){const d=i[f];ul.setFromBufferAttribute(d),this.morphTargetsRelative?(_n.addVectors(si.min,ul.min),si.expandByPoint(_n),_n.addVectors(si.max,ul.max),si.expandByPoint(_n)):(si.expandByPoint(ul.min),si.expandByPoint(ul.max))}si.getCenter(s);let l=0;for(let f=0,h=e.count;f<h;f++)_n.fromBufferAttribute(e,f),l=Math.max(l,s.distanceToSquared(_n));if(i)for(let f=0,h=i.length;f<h;f++){const d=i[f],p=this.morphTargetsRelative;for(let _=0,v=d.count;_<v;_++)_n.fromBufferAttribute(d,_),p&&(Ws.fromBufferAttribute(e,_),_n.add(Ws)),l=Math.max(l,s.distanceToSquared(_n))}this.boundingSphere.radius=Math.sqrt(l),isNaN(this.boundingSphere.radius)&&console.error('THREE.BufferGeometry.computeBoundingSphere(): Computed radius is NaN. The "position" attribute is likely to have NaN values.',this)}}computeTangents(){const e=this.index,i=this.attributes;if(e===null||i.position===void 0||i.normal===void 0||i.uv===void 0){console.error("THREE.BufferGeometry: .computeTangents() failed. Missing required attributes (index, position, normal or uv)");return}const s=i.position,l=i.normal,f=i.uv;this.hasAttribute("tangent")===!1&&this.setAttribute("tangent",new oi(new Float32Array(4*s.count),4));const h=this.getAttribute("tangent"),d=[],p=[];for(let F=0;F<s.count;F++)d[F]=new rt,p[F]=new rt;const _=new rt,v=new rt,g=new rt,S=new Ue,M=new Ue,b=new Ue,C=new rt,y=new rt;function x(F,D,w){_.fromBufferAttribute(s,F),v.fromBufferAttribute(s,D),g.fromBufferAttribute(s,w),S.fromBufferAttribute(f,F),M.fromBufferAttribute(f,D),b.fromBufferAttribute(f,w),v.sub(_),g.sub(_),M.sub(S),b.sub(S);const B=1/(M.x*b.y-b.x*M.y);isFinite(B)&&(C.copy(v).multiplyScalar(b.y).addScaledVector(g,-M.y).multiplyScalar(B),y.copy(g).multiplyScalar(M.x).addScaledVector(v,-b.x).multiplyScalar(B),d[F].add(C),d[D].add(C),d[w].add(C),p[F].add(y),p[D].add(y),p[w].add(y))}let z=this.groups;z.length===0&&(z=[{start:0,count:e.count}]);for(let F=0,D=z.length;F<D;++F){const w=z[F],B=w.start,ut=w.count;for(let ct=B,gt=B+ut;ct<gt;ct+=3)x(e.getX(ct+0),e.getX(ct+1),e.getX(ct+2))}const P=new rt,U=new rt,nt=new rt,G=new rt;function O(F){nt.fromBufferAttribute(l,F),G.copy(nt);const D=d[F];P.copy(D),P.sub(nt.multiplyScalar(nt.dot(D))).normalize(),U.crossVectors(G,D);const B=U.dot(p[F])<0?-1:1;h.setXYZW(F,P.x,P.y,P.z,B)}for(let F=0,D=z.length;F<D;++F){const w=z[F],B=w.start,ut=w.count;for(let ct=B,gt=B+ut;ct<gt;ct+=3)O(e.getX(ct+0)),O(e.getX(ct+1)),O(e.getX(ct+2))}}computeVertexNormals(){const e=this.index,i=this.getAttribute("position");if(i!==void 0){let s=this.getAttribute("normal");if(s===void 0)s=new oi(new Float32Array(i.count*3),3),this.setAttribute("normal",s);else for(let S=0,M=s.count;S<M;S++)s.setXYZ(S,0,0,0);const l=new rt,f=new rt,h=new rt,d=new rt,p=new rt,_=new rt,v=new rt,g=new rt;if(e)for(let S=0,M=e.count;S<M;S+=3){const b=e.getX(S+0),C=e.getX(S+1),y=e.getX(S+2);l.fromBufferAttribute(i,b),f.fromBufferAttribute(i,C),h.fromBufferAttribute(i,y),v.subVectors(h,f),g.subVectors(l,f),v.cross(g),d.fromBufferAttribute(s,b),p.fromBufferAttribute(s,C),_.fromBufferAttribute(s,y),d.add(v),p.add(v),_.add(v),s.setXYZ(b,d.x,d.y,d.z),s.setXYZ(C,p.x,p.y,p.z),s.setXYZ(y,_.x,_.y,_.z)}else for(let S=0,M=i.count;S<M;S+=3)l.fromBufferAttribute(i,S+0),f.fromBufferAttribute(i,S+1),h.fromBufferAttribute(i,S+2),v.subVectors(h,f),g.subVectors(l,f),v.cross(g),s.setXYZ(S+0,v.x,v.y,v.z),s.setXYZ(S+1,v.x,v.y,v.z),s.setXYZ(S+2,v.x,v.y,v.z);this.normalizeNormals(),s.needsUpdate=!0}}normalizeNormals(){const e=this.attributes.normal;for(let i=0,s=e.count;i<s;i++)_n.fromBufferAttribute(e,i),_n.normalize(),e.setXYZ(i,_n.x,_n.y,_n.z)}toNonIndexed(){function e(d,p){const _=d.array,v=d.itemSize,g=d.normalized,S=new _.constructor(p.length*v);let M=0,b=0;for(let C=0,y=p.length;C<y;C++){d.isInterleavedBufferAttribute?M=p[C]*d.data.stride+d.offset:M=p[C]*v;for(let x=0;x<v;x++)S[b++]=_[M++]}return new oi(S,v,g)}if(this.index===null)return console.warn("THREE.BufferGeometry.toNonIndexed(): BufferGeometry is already non-indexed."),this;const i=new yi,s=this.index.array,l=this.attributes;for(const d in l){const p=l[d],_=e(p,s);i.setAttribute(d,_)}const f=this.morphAttributes;for(const d in f){const p=[],_=f[d];for(let v=0,g=_.length;v<g;v++){const S=_[v],M=e(S,s);p.push(M)}i.morphAttributes[d]=p}i.morphTargetsRelative=this.morphTargetsRelative;const h=this.groups;for(let d=0,p=h.length;d<p;d++){const _=h[d];i.addGroup(_.start,_.count,_.materialIndex)}return i}toJSON(){const e={metadata:{version:4.6,type:"BufferGeometry",generator:"BufferGeometry.toJSON"}};if(e.uuid=this.uuid,e.type=this.type,this.name!==""&&(e.name=this.name),Object.keys(this.userData).length>0&&(e.userData=this.userData),this.parameters!==void 0){const p=this.parameters;for(const _ in p)p[_]!==void 0&&(e[_]=p[_]);return e}e.data={attributes:{}};const i=this.index;i!==null&&(e.data.index={type:i.array.constructor.name,array:Array.prototype.slice.call(i.array)});const s=this.attributes;for(const p in s){const _=s[p];e.data.attributes[p]=_.toJSON(e.data)}const l={};let f=!1;for(const p in this.morphAttributes){const _=this.morphAttributes[p],v=[];for(let g=0,S=_.length;g<S;g++){const M=_[g];v.push(M.toJSON(e.data))}v.length>0&&(l[p]=v,f=!0)}f&&(e.data.morphAttributes=l,e.data.morphTargetsRelative=this.morphTargetsRelative);const h=this.groups;h.length>0&&(e.data.groups=JSON.parse(JSON.stringify(h)));const d=this.boundingSphere;return d!==null&&(e.data.boundingSphere={center:d.center.toArray(),radius:d.radius}),e}clone(){return new this.constructor().copy(this)}copy(e){this.index=null,this.attributes={},this.morphAttributes={},this.groups=[],this.boundingBox=null,this.boundingSphere=null;const i={};this.name=e.name;const s=e.index;s!==null&&this.setIndex(s.clone(i));const l=e.attributes;for(const _ in l){const v=l[_];this.setAttribute(_,v.clone(i))}const f=e.morphAttributes;for(const _ in f){const v=[],g=f[_];for(let S=0,M=g.length;S<M;S++)v.push(g[S].clone(i));this.morphAttributes[_]=v}this.morphTargetsRelative=e.morphTargetsRelative;const h=e.groups;for(let _=0,v=h.length;_<v;_++){const g=h[_];this.addGroup(g.start,g.count,g.materialIndex)}const d=e.boundingBox;d!==null&&(this.boundingBox=d.clone());const p=e.boundingSphere;return p!==null&&(this.boundingSphere=p.clone()),this.drawRange.start=e.drawRange.start,this.drawRange.count=e.drawRange.count,this.userData=e.userData,this}dispose(){this.dispatchEvent({type:"dispose"})}}const Gv=new We,Hr=new qp,nu=new wu,Vv=new rt,iu=new rt,au=new rt,ru=new rt,Id=new rt,su=new rt,kv=new rt,ou=new rt;class Li extends Tn{constructor(e=new yi,i=new Jx){super(),this.isMesh=!0,this.type="Mesh",this.geometry=e,this.material=i,this.updateMorphTargets()}copy(e,i){return super.copy(e,i),e.morphTargetInfluences!==void 0&&(this.morphTargetInfluences=e.morphTargetInfluences.slice()),e.morphTargetDictionary!==void 0&&(this.morphTargetDictionary=Object.assign({},e.morphTargetDictionary)),this.material=Array.isArray(e.material)?e.material.slice():e.material,this.geometry=e.geometry,this}updateMorphTargets(){const i=this.geometry.morphAttributes,s=Object.keys(i);if(s.length>0){const l=i[s[0]];if(l!==void 0){this.morphTargetInfluences=[],this.morphTargetDictionary={};for(let f=0,h=l.length;f<h;f++){const d=l[f].name||String(f);this.morphTargetInfluences.push(0),this.morphTargetDictionary[d]=f}}}}getVertexPosition(e,i){const s=this.geometry,l=s.attributes.position,f=s.morphAttributes.position,h=s.morphTargetsRelative;i.fromBufferAttribute(l,e);const d=this.morphTargetInfluences;if(f&&d){su.set(0,0,0);for(let p=0,_=f.length;p<_;p++){const v=d[p],g=f[p];v!==0&&(Id.fromBufferAttribute(g,e),h?su.addScaledVector(Id,v):su.addScaledVector(Id.sub(i),v))}i.add(su)}return i}raycast(e,i){const s=this.geometry,l=this.material,f=this.matrixWorld;l!==void 0&&(s.boundingSphere===null&&s.computeBoundingSphere(),nu.copy(s.boundingSphere),nu.applyMatrix4(f),Hr.copy(e.ray).recast(e.near),!(nu.containsPoint(Hr.origin)===!1&&(Hr.intersectSphere(nu,Vv)===null||Hr.origin.distanceToSquared(Vv)>(e.far-e.near)**2))&&(Gv.copy(f).invert(),Hr.copy(e.ray).applyMatrix4(Gv),!(s.boundingBox!==null&&Hr.intersectsBox(s.boundingBox)===!1)&&this._computeIntersections(e,i,Hr)))}_computeIntersections(e,i,s){let l;const f=this.geometry,h=this.material,d=f.index,p=f.attributes.position,_=f.attributes.uv,v=f.attributes.uv1,g=f.attributes.normal,S=f.groups,M=f.drawRange;if(d!==null)if(Array.isArray(h))for(let b=0,C=S.length;b<C;b++){const y=S[b],x=h[y.materialIndex],z=Math.max(y.start,M.start),P=Math.min(d.count,Math.min(y.start+y.count,M.start+M.count));for(let U=z,nt=P;U<nt;U+=3){const G=d.getX(U),O=d.getX(U+1),F=d.getX(U+2);l=lu(this,x,e,s,_,v,g,G,O,F),l&&(l.faceIndex=Math.floor(U/3),l.face.materialIndex=y.materialIndex,i.push(l))}}else{const b=Math.max(0,M.start),C=Math.min(d.count,M.start+M.count);for(let y=b,x=C;y<x;y+=3){const z=d.getX(y),P=d.getX(y+1),U=d.getX(y+2);l=lu(this,h,e,s,_,v,g,z,P,U),l&&(l.faceIndex=Math.floor(y/3),i.push(l))}}else if(p!==void 0)if(Array.isArray(h))for(let b=0,C=S.length;b<C;b++){const y=S[b],x=h[y.materialIndex],z=Math.max(y.start,M.start),P=Math.min(p.count,Math.min(y.start+y.count,M.start+M.count));for(let U=z,nt=P;U<nt;U+=3){const G=U,O=U+1,F=U+2;l=lu(this,x,e,s,_,v,g,G,O,F),l&&(l.faceIndex=Math.floor(U/3),l.face.materialIndex=y.materialIndex,i.push(l))}}else{const b=Math.max(0,M.start),C=Math.min(p.count,M.start+M.count);for(let y=b,x=C;y<x;y+=3){const z=y,P=y+1,U=y+2;l=lu(this,h,e,s,_,v,g,z,P,U),l&&(l.faceIndex=Math.floor(y/3),i.push(l))}}}}function QT(o,e,i,s,l,f,h,d){let p;if(e.side===Yn?p=s.intersectTriangle(h,f,l,!0,d):p=s.intersectTriangle(l,f,h,e.side===hr,d),p===null)return null;ou.copy(d),ou.applyMatrix4(o.matrixWorld);const _=i.ray.origin.distanceTo(ou);return _<i.near||_>i.far?null:{distance:_,point:ou.clone(),object:o}}function lu(o,e,i,s,l,f,h,d,p,_){o.getVertexPosition(d,iu),o.getVertexPosition(p,au),o.getVertexPosition(_,ru);const v=QT(o,e,i,s,iu,au,ru,kv);if(v){const g=new rt;Ui.getBarycoord(kv,iu,au,ru,g),l&&(v.uv=Ui.getInterpolatedAttribute(l,d,p,_,g,new Ue)),f&&(v.uv1=Ui.getInterpolatedAttribute(f,d,p,_,g,new Ue)),h&&(v.normal=Ui.getInterpolatedAttribute(h,d,p,_,g,new rt),v.normal.dot(s.direction)>0&&v.normal.multiplyScalar(-1));const S={a:d,b:p,c:_,normal:new rt,materialIndex:0};Ui.getNormal(iu,au,ru,S.normal),v.face=S,v.barycoord=g}return v}class xl extends yi{constructor(e=1,i=1,s=1,l=1,f=1,h=1){super(),this.type="BoxGeometry",this.parameters={width:e,height:i,depth:s,widthSegments:l,heightSegments:f,depthSegments:h};const d=this;l=Math.floor(l),f=Math.floor(f),h=Math.floor(h);const p=[],_=[],v=[],g=[];let S=0,M=0;b("z","y","x",-1,-1,s,i,e,h,f,0),b("z","y","x",1,-1,s,i,-e,h,f,1),b("x","z","y",1,1,e,s,i,l,h,2),b("x","z","y",1,-1,e,s,-i,l,h,3),b("x","y","z",1,-1,e,i,s,l,f,4),b("x","y","z",-1,-1,e,i,-s,l,f,5),this.setIndex(p),this.setAttribute("position",new jn(_,3)),this.setAttribute("normal",new jn(v,3)),this.setAttribute("uv",new jn(g,2));function b(C,y,x,z,P,U,nt,G,O,F,D){const w=U/O,B=nt/F,ut=U/2,ct=nt/2,gt=G/2,st=O+1,q=F+1;let it=0,j=0;const St=new rt;for(let yt=0;yt<q;yt++){const Gt=yt*B-ct;for(let ne=0;ne<st;ne++){const Dt=ne*w-ut;St[C]=Dt*z,St[y]=Gt*P,St[x]=gt,_.push(St.x,St.y,St.z),St[C]=0,St[y]=0,St[x]=G>0?1:-1,v.push(St.x,St.y,St.z),g.push(ne/O),g.push(1-yt/F),it+=1}}for(let yt=0;yt<F;yt++)for(let Gt=0;Gt<O;Gt++){const ne=S+Gt+st*yt,Dt=S+Gt+st*(yt+1),A=S+(Gt+1)+st*(yt+1),H=S+(Gt+1)+st*yt;p.push(ne,Dt,H),p.push(Dt,A,H),j+=6}d.addGroup(M,j,D),M+=j,S+=it}}copy(e){return super.copy(e),this.parameters=Object.assign({},e.parameters),this}static fromJSON(e){return new xl(e.width,e.height,e.depth,e.widthSegments,e.heightSegments,e.depthSegments)}}function so(o){const e={};for(const i in o){e[i]={};for(const s in o[i]){const l=o[i][s];l&&(l.isColor||l.isMatrix3||l.isMatrix4||l.isVector2||l.isVector3||l.isVector4||l.isTexture||l.isQuaternion)?l.isRenderTargetTexture?(console.warn("UniformsUtils: Textures of render targets cannot be cloned via cloneUniforms() or mergeUniforms()."),e[i][s]=null):e[i][s]=l.clone():Array.isArray(l)?e[i][s]=l.slice():e[i][s]=l}}return e}function In(o){const e={};for(let i=0;i<o.length;i++){const s=so(o[i]);for(const l in s)e[l]=s[l]}return e}function JT(o){const e=[];for(let i=0;i<o.length;i++)e.push(o[i].clone());return e}function tS(o){const e=o.getRenderTarget();return e===null?o.outputColorSpace:e.isXRRenderTarget===!0?e.texture.colorSpace:Ce.workingColorSpace}const $T={clone:so,merge:In};var tb=`void main() {
	gl_Position = projectionMatrix * modelViewMatrix * vec4( position, 1.0 );
}`,eb=`void main() {
	gl_FragColor = vec4( 1.0, 0.0, 0.0, 1.0 );
}`;class dr extends co{static get type(){return"ShaderMaterial"}constructor(e){super(),this.isShaderMaterial=!0,this.defines={},this.uniforms={},this.uniformsGroups=[],this.vertexShader=tb,this.fragmentShader=eb,this.linewidth=1,this.wireframe=!1,this.wireframeLinewidth=1,this.fog=!1,this.lights=!1,this.clipping=!1,this.forceSinglePass=!0,this.extensions={clipCullDistance:!1,multiDraw:!1},this.defaultAttributeValues={color:[1,1,1],uv:[0,0],uv1:[0,0]},this.index0AttributeName=void 0,this.uniformsNeedUpdate=!1,this.glslVersion=null,e!==void 0&&this.setValues(e)}copy(e){return super.copy(e),this.fragmentShader=e.fragmentShader,this.vertexShader=e.vertexShader,this.uniforms=so(e.uniforms),this.uniformsGroups=JT(e.uniformsGroups),this.defines=Object.assign({},e.defines),this.wireframe=e.wireframe,this.wireframeLinewidth=e.wireframeLinewidth,this.fog=e.fog,this.lights=e.lights,this.clipping=e.clipping,this.extensions=Object.assign({},e.extensions),this.glslVersion=e.glslVersion,this}toJSON(e){const i=super.toJSON(e);i.glslVersion=this.glslVersion,i.uniforms={};for(const l in this.uniforms){const h=this.uniforms[l].value;h&&h.isTexture?i.uniforms[l]={type:"t",value:h.toJSON(e).uuid}:h&&h.isColor?i.uniforms[l]={type:"c",value:h.getHex()}:h&&h.isVector2?i.uniforms[l]={type:"v2",value:h.toArray()}:h&&h.isVector3?i.uniforms[l]={type:"v3",value:h.toArray()}:h&&h.isVector4?i.uniforms[l]={type:"v4",value:h.toArray()}:h&&h.isMatrix3?i.uniforms[l]={type:"m3",value:h.toArray()}:h&&h.isMatrix4?i.uniforms[l]={type:"m4",value:h.toArray()}:i.uniforms[l]={value:h}}Object.keys(this.defines).length>0&&(i.defines=this.defines),i.vertexShader=this.vertexShader,i.fragmentShader=this.fragmentShader,i.lights=this.lights,i.clipping=this.clipping;const s={};for(const l in this.extensions)this.extensions[l]===!0&&(s[l]=!0);return Object.keys(s).length>0&&(i.extensions=s),i}}class eS extends Tn{constructor(){super(),this.isCamera=!0,this.type="Camera",this.matrixWorldInverse=new We,this.projectionMatrix=new We,this.projectionMatrixInverse=new We,this.coordinateSystem=ya}copy(e,i){return super.copy(e,i),this.matrixWorldInverse.copy(e.matrixWorldInverse),this.projectionMatrix.copy(e.projectionMatrix),this.projectionMatrixInverse.copy(e.projectionMatrixInverse),this.coordinateSystem=e.coordinateSystem,this}getWorldDirection(e){return super.getWorldDirection(e).negate()}updateMatrixWorld(e){super.updateMatrixWorld(e),this.matrixWorldInverse.copy(this.matrixWorld).invert()}updateWorldMatrix(e,i){super.updateWorldMatrix(e,i),this.matrixWorldInverse.copy(this.matrixWorld).invert()}clone(){return new this.constructor().copy(this)}}const rr=new rt,Xv=new Ue,qv=new Ue;class Si extends eS{constructor(e=50,i=1,s=.1,l=2e3){super(),this.isPerspectiveCamera=!0,this.type="PerspectiveCamera",this.fov=e,this.zoom=1,this.near=s,this.far=l,this.focus=10,this.aspect=i,this.view=null,this.filmGauge=35,this.filmOffset=0,this.updateProjectionMatrix()}copy(e,i){return super.copy(e,i),this.fov=e.fov,this.zoom=e.zoom,this.near=e.near,this.far=e.far,this.focus=e.focus,this.aspect=e.aspect,this.view=e.view===null?null:Object.assign({},e.view),this.filmGauge=e.filmGauge,this.filmOffset=e.filmOffset,this}setFocalLength(e){const i=.5*this.getFilmHeight()/e;this.fov=Op*2*Math.atan(i),this.updateProjectionMatrix()}getFocalLength(){const e=Math.tan(_d*.5*this.fov);return .5*this.getFilmHeight()/e}getEffectiveFOV(){return Op*2*Math.atan(Math.tan(_d*.5*this.fov)/this.zoom)}getFilmWidth(){return this.filmGauge*Math.min(this.aspect,1)}getFilmHeight(){return this.filmGauge/Math.max(this.aspect,1)}getViewBounds(e,i,s){rr.set(-1,-1,.5).applyMatrix4(this.projectionMatrixInverse),i.set(rr.x,rr.y).multiplyScalar(-e/rr.z),rr.set(1,1,.5).applyMatrix4(this.projectionMatrixInverse),s.set(rr.x,rr.y).multiplyScalar(-e/rr.z)}getViewSize(e,i){return this.getViewBounds(e,Xv,qv),i.subVectors(qv,Xv)}setViewOffset(e,i,s,l,f,h){this.aspect=e/i,this.view===null&&(this.view={enabled:!0,fullWidth:1,fullHeight:1,offsetX:0,offsetY:0,width:1,height:1}),this.view.enabled=!0,this.view.fullWidth=e,this.view.fullHeight=i,this.view.offsetX=s,this.view.offsetY=l,this.view.width=f,this.view.height=h,this.updateProjectionMatrix()}clearViewOffset(){this.view!==null&&(this.view.enabled=!1),this.updateProjectionMatrix()}updateProjectionMatrix(){const e=this.near;let i=e*Math.tan(_d*.5*this.fov)/this.zoom,s=2*i,l=this.aspect*s,f=-.5*l;const h=this.view;if(this.view!==null&&this.view.enabled){const p=h.fullWidth,_=h.fullHeight;f+=h.offsetX*l/p,i-=h.offsetY*s/_,l*=h.width/p,s*=h.height/_}const d=this.filmOffset;d!==0&&(f+=e*d/this.getFilmWidth()),this.projectionMatrix.makePerspective(f,f+l,i,i-s,e,this.far,this.coordinateSystem),this.projectionMatrixInverse.copy(this.projectionMatrix).invert()}toJSON(e){const i=super.toJSON(e);return i.object.fov=this.fov,i.object.zoom=this.zoom,i.object.near=this.near,i.object.far=this.far,i.object.focus=this.focus,i.object.aspect=this.aspect,this.view!==null&&(i.object.view=Object.assign({},this.view)),i.object.filmGauge=this.filmGauge,i.object.filmOffset=this.filmOffset,i}}const js=-90,Zs=1;class nb extends Tn{constructor(e,i,s){super(),this.type="CubeCamera",this.renderTarget=s,this.coordinateSystem=null,this.activeMipmapLevel=0;const l=new Si(js,Zs,e,i);l.layers=this.layers,this.add(l);const f=new Si(js,Zs,e,i);f.layers=this.layers,this.add(f);const h=new Si(js,Zs,e,i);h.layers=this.layers,this.add(h);const d=new Si(js,Zs,e,i);d.layers=this.layers,this.add(d);const p=new Si(js,Zs,e,i);p.layers=this.layers,this.add(p);const _=new Si(js,Zs,e,i);_.layers=this.layers,this.add(_)}updateCoordinateSystem(){const e=this.coordinateSystem,i=this.children.concat(),[s,l,f,h,d,p]=i;for(const _ of i)this.remove(_);if(e===ya)s.up.set(0,1,0),s.lookAt(1,0,0),l.up.set(0,1,0),l.lookAt(-1,0,0),f.up.set(0,0,-1),f.lookAt(0,1,0),h.up.set(0,0,1),h.lookAt(0,-1,0),d.up.set(0,1,0),d.lookAt(0,0,1),p.up.set(0,1,0),p.lookAt(0,0,-1);else if(e===Eu)s.up.set(0,-1,0),s.lookAt(-1,0,0),l.up.set(0,-1,0),l.lookAt(1,0,0),f.up.set(0,0,1),f.lookAt(0,1,0),h.up.set(0,0,-1),h.lookAt(0,-1,0),d.up.set(0,-1,0),d.lookAt(0,0,1),p.up.set(0,-1,0),p.lookAt(0,0,-1);else throw new Error("THREE.CubeCamera.updateCoordinateSystem(): Invalid coordinate system: "+e);for(const _ of i)this.add(_),_.updateMatrixWorld()}update(e,i){this.parent===null&&this.updateMatrixWorld();const{renderTarget:s,activeMipmapLevel:l}=this;this.coordinateSystem!==e.coordinateSystem&&(this.coordinateSystem=e.coordinateSystem,this.updateCoordinateSystem());const[f,h,d,p,_,v]=this.children,g=e.getRenderTarget(),S=e.getActiveCubeFace(),M=e.getActiveMipmapLevel(),b=e.xr.enabled;e.xr.enabled=!1;const C=s.texture.generateMipmaps;s.texture.generateMipmaps=!1,e.setRenderTarget(s,0,l),e.render(i,f),e.setRenderTarget(s,1,l),e.render(i,h),e.setRenderTarget(s,2,l),e.render(i,d),e.setRenderTarget(s,3,l),e.render(i,p),e.setRenderTarget(s,4,l),e.render(i,_),s.texture.generateMipmaps=C,e.setRenderTarget(s,5,l),e.render(i,v),e.setRenderTarget(g,S,M),e.xr.enabled=b,s.texture.needsPMREMUpdate=!0}}class nS extends Wn{constructor(e,i,s,l,f,h,d,p,_,v){e=e!==void 0?e:[],i=i!==void 0?i:no,super(e,i,s,l,f,h,d,p,_,v),this.isCubeTexture=!0,this.flipY=!1}get images(){return this.image}set images(e){this.image=e}}class ib extends Kr{constructor(e=1,i={}){super(e,e,i),this.isWebGLCubeRenderTarget=!0;const s={width:e,height:e,depth:1},l=[s,s,s,s,s,s];this.texture=new nS(l,i.mapping,i.wrapS,i.wrapT,i.magFilter,i.minFilter,i.format,i.type,i.anisotropy,i.colorSpace),this.texture.isRenderTargetTexture=!0,this.texture.generateMipmaps=i.generateMipmaps!==void 0?i.generateMipmaps:!1,this.texture.minFilter=i.minFilter!==void 0?i.minFilter:ji}fromEquirectangularTexture(e,i){this.texture.type=i.type,this.texture.colorSpace=i.colorSpace,this.texture.generateMipmaps=i.generateMipmaps,this.texture.minFilter=i.minFilter,this.texture.magFilter=i.magFilter;const s={uniforms:{tEquirect:{value:null}},vertexShader:`

				varying vec3 vWorldDirection;

				vec3 transformDirection( in vec3 dir, in mat4 matrix ) {

					return normalize( ( matrix * vec4( dir, 0.0 ) ).xyz );

				}

				void main() {

					vWorldDirection = transformDirection( position, modelMatrix );

					#include <begin_vertex>
					#include <project_vertex>

				}
			`,fragmentShader:`

				uniform sampler2D tEquirect;

				varying vec3 vWorldDirection;

				#include <common>

				void main() {

					vec3 direction = normalize( vWorldDirection );

					vec2 sampleUV = equirectUv( direction );

					gl_FragColor = texture2D( tEquirect, sampleUV );

				}
			`},l=new xl(5,5,5),f=new dr({name:"CubemapFromEquirect",uniforms:so(s.uniforms),vertexShader:s.vertexShader,fragmentShader:s.fragmentShader,side:Yn,blending:ur});f.uniforms.tEquirect.value=i;const h=new Li(l,f),d=i.minFilter;return i.minFilter===jr&&(i.minFilter=ji),new nb(1,10,this).update(e,h),i.minFilter=d,h.geometry.dispose(),h.material.dispose(),this}clear(e,i,s,l){const f=e.getRenderTarget();for(let h=0;h<6;h++)e.setRenderTarget(this,h),e.clear(i,s,l);e.setRenderTarget(f)}}const Bd=new rt,ab=new rt,rb=new fe;class or{constructor(e=new rt(1,0,0),i=0){this.isPlane=!0,this.normal=e,this.constant=i}set(e,i){return this.normal.copy(e),this.constant=i,this}setComponents(e,i,s,l){return this.normal.set(e,i,s),this.constant=l,this}setFromNormalAndCoplanarPoint(e,i){return this.normal.copy(e),this.constant=-i.dot(this.normal),this}setFromCoplanarPoints(e,i,s){const l=Bd.subVectors(s,i).cross(ab.subVectors(e,i)).normalize();return this.setFromNormalAndCoplanarPoint(l,e),this}copy(e){return this.normal.copy(e.normal),this.constant=e.constant,this}normalize(){const e=1/this.normal.length();return this.normal.multiplyScalar(e),this.constant*=e,this}negate(){return this.constant*=-1,this.normal.negate(),this}distanceToPoint(e){return this.normal.dot(e)+this.constant}distanceToSphere(e){return this.distanceToPoint(e.center)-e.radius}projectPoint(e,i){return i.copy(e).addScaledVector(this.normal,-this.distanceToPoint(e))}intersectLine(e,i){const s=e.delta(Bd),l=this.normal.dot(s);if(l===0)return this.distanceToPoint(e.start)===0?i.copy(e.start):null;const f=-(e.start.dot(this.normal)+this.constant)/l;return f<0||f>1?null:i.copy(e.start).addScaledVector(s,f)}intersectsLine(e){const i=this.distanceToPoint(e.start),s=this.distanceToPoint(e.end);return i<0&&s>0||s<0&&i>0}intersectsBox(e){return e.intersectsPlane(this)}intersectsSphere(e){return e.intersectsPlane(this)}coplanarPoint(e){return e.copy(this.normal).multiplyScalar(-this.constant)}applyMatrix4(e,i){const s=i||rb.getNormalMatrix(e),l=this.coplanarPoint(Bd).applyMatrix4(e),f=this.normal.applyMatrix3(s).normalize();return this.constant=-l.dot(f),this}translate(e){return this.constant-=e.dot(this.normal),this}equals(e){return e.normal.equals(this.normal)&&e.constant===this.constant}clone(){return new this.constructor().copy(this)}}const Gr=new wu,cu=new rt;class jp{constructor(e=new or,i=new or,s=new or,l=new or,f=new or,h=new or){this.planes=[e,i,s,l,f,h]}set(e,i,s,l,f,h){const d=this.planes;return d[0].copy(e),d[1].copy(i),d[2].copy(s),d[3].copy(l),d[4].copy(f),d[5].copy(h),this}copy(e){const i=this.planes;for(let s=0;s<6;s++)i[s].copy(e.planes[s]);return this}setFromProjectionMatrix(e,i=ya){const s=this.planes,l=e.elements,f=l[0],h=l[1],d=l[2],p=l[3],_=l[4],v=l[5],g=l[6],S=l[7],M=l[8],b=l[9],C=l[10],y=l[11],x=l[12],z=l[13],P=l[14],U=l[15];if(s[0].setComponents(p-f,S-_,y-M,U-x).normalize(),s[1].setComponents(p+f,S+_,y+M,U+x).normalize(),s[2].setComponents(p+h,S+v,y+b,U+z).normalize(),s[3].setComponents(p-h,S-v,y-b,U-z).normalize(),s[4].setComponents(p-d,S-g,y-C,U-P).normalize(),i===ya)s[5].setComponents(p+d,S+g,y+C,U+P).normalize();else if(i===Eu)s[5].setComponents(d,g,C,P).normalize();else throw new Error("THREE.Frustum.setFromProjectionMatrix(): Invalid coordinate system: "+i);return this}intersectsObject(e){if(e.boundingSphere!==void 0)e.boundingSphere===null&&e.computeBoundingSphere(),Gr.copy(e.boundingSphere).applyMatrix4(e.matrixWorld);else{const i=e.geometry;i.boundingSphere===null&&i.computeBoundingSphere(),Gr.copy(i.boundingSphere).applyMatrix4(e.matrixWorld)}return this.intersectsSphere(Gr)}intersectsSprite(e){return Gr.center.set(0,0,0),Gr.radius=.7071067811865476,Gr.applyMatrix4(e.matrixWorld),this.intersectsSphere(Gr)}intersectsSphere(e){const i=this.planes,s=e.center,l=-e.radius;for(let f=0;f<6;f++)if(i[f].distanceToPoint(s)<l)return!1;return!0}intersectsBox(e){const i=this.planes;for(let s=0;s<6;s++){const l=i[s];if(cu.x=l.normal.x>0?e.max.x:e.min.x,cu.y=l.normal.y>0?e.max.y:e.min.y,cu.z=l.normal.z>0?e.max.z:e.min.z,l.distanceToPoint(cu)<0)return!1}return!0}containsPoint(e){const i=this.planes;for(let s=0;s<6;s++)if(i[s].distanceToPoint(e)<0)return!1;return!0}clone(){return new this.constructor().copy(this)}}function iS(){let o=null,e=!1,i=null,s=null;function l(f,h){i(f,h),s=o.requestAnimationFrame(l)}return{start:function(){e!==!0&&i!==null&&(s=o.requestAnimationFrame(l),e=!0)},stop:function(){o.cancelAnimationFrame(s),e=!1},setAnimationLoop:function(f){i=f},setContext:function(f){o=f}}}function sb(o){const e=new WeakMap;function i(d,p){const _=d.array,v=d.usage,g=_.byteLength,S=o.createBuffer();o.bindBuffer(p,S),o.bufferData(p,_,v),d.onUploadCallback();let M;if(_ instanceof Float32Array)M=o.FLOAT;else if(_ instanceof Uint16Array)d.isFloat16BufferAttribute?M=o.HALF_FLOAT:M=o.UNSIGNED_SHORT;else if(_ instanceof Int16Array)M=o.SHORT;else if(_ instanceof Uint32Array)M=o.UNSIGNED_INT;else if(_ instanceof Int32Array)M=o.INT;else if(_ instanceof Int8Array)M=o.BYTE;else if(_ instanceof Uint8Array)M=o.UNSIGNED_BYTE;else if(_ instanceof Uint8ClampedArray)M=o.UNSIGNED_BYTE;else throw new Error("THREE.WebGLAttributes: Unsupported buffer data format: "+_);return{buffer:S,type:M,bytesPerElement:_.BYTES_PER_ELEMENT,version:d.version,size:g}}function s(d,p,_){const v=p.array,g=p.updateRanges;if(o.bindBuffer(_,d),g.length===0)o.bufferSubData(_,0,v);else{g.sort((M,b)=>M.start-b.start);let S=0;for(let M=1;M<g.length;M++){const b=g[S],C=g[M];C.start<=b.start+b.count+1?b.count=Math.max(b.count,C.start+C.count-b.start):(++S,g[S]=C)}g.length=S+1;for(let M=0,b=g.length;M<b;M++){const C=g[M];o.bufferSubData(_,C.start*v.BYTES_PER_ELEMENT,v,C.start,C.count)}p.clearUpdateRanges()}p.onUploadCallback()}function l(d){return d.isInterleavedBufferAttribute&&(d=d.data),e.get(d)}function f(d){d.isInterleavedBufferAttribute&&(d=d.data);const p=e.get(d);p&&(o.deleteBuffer(p.buffer),e.delete(d))}function h(d,p){if(d.isInterleavedBufferAttribute&&(d=d.data),d.isGLBufferAttribute){const v=e.get(d);(!v||v.version<d.version)&&e.set(d,{buffer:d.buffer,type:d.type,bytesPerElement:d.elementSize,version:d.version});return}const _=e.get(d);if(_===void 0)e.set(d,i(d,p));else if(_.version<d.version){if(_.size!==d.array.byteLength)throw new Error("THREE.WebGLAttributes: The size of the buffer attribute's array buffer does not match the original size. Resizing buffer attributes is not supported.");s(_.buffer,d,p),_.version=d.version}}return{get:l,remove:f,update:h}}class Du extends yi{constructor(e=1,i=1,s=1,l=1){super(),this.type="PlaneGeometry",this.parameters={width:e,height:i,widthSegments:s,heightSegments:l};const f=e/2,h=i/2,d=Math.floor(s),p=Math.floor(l),_=d+1,v=p+1,g=e/d,S=i/p,M=[],b=[],C=[],y=[];for(let x=0;x<v;x++){const z=x*S-h;for(let P=0;P<_;P++){const U=P*g-f;b.push(U,-z,0),C.push(0,0,1),y.push(P/d),y.push(1-x/p)}}for(let x=0;x<p;x++)for(let z=0;z<d;z++){const P=z+_*x,U=z+_*(x+1),nt=z+1+_*(x+1),G=z+1+_*x;M.push(P,U,G),M.push(U,nt,G)}this.setIndex(M),this.setAttribute("position",new jn(b,3)),this.setAttribute("normal",new jn(C,3)),this.setAttribute("uv",new jn(y,2))}copy(e){return super.copy(e),this.parameters=Object.assign({},e.parameters),this}static fromJSON(e){return new Du(e.width,e.height,e.widthSegments,e.heightSegments)}}var ob=`#ifdef USE_ALPHAHASH
	if ( diffuseColor.a < getAlphaHashThreshold( vPosition ) ) discard;
#endif`,lb=`#ifdef USE_ALPHAHASH
	const float ALPHA_HASH_SCALE = 0.05;
	float hash2D( vec2 value ) {
		return fract( 1.0e4 * sin( 17.0 * value.x + 0.1 * value.y ) * ( 0.1 + abs( sin( 13.0 * value.y + value.x ) ) ) );
	}
	float hash3D( vec3 value ) {
		return hash2D( vec2( hash2D( value.xy ), value.z ) );
	}
	float getAlphaHashThreshold( vec3 position ) {
		float maxDeriv = max(
			length( dFdx( position.xyz ) ),
			length( dFdy( position.xyz ) )
		);
		float pixScale = 1.0 / ( ALPHA_HASH_SCALE * maxDeriv );
		vec2 pixScales = vec2(
			exp2( floor( log2( pixScale ) ) ),
			exp2( ceil( log2( pixScale ) ) )
		);
		vec2 alpha = vec2(
			hash3D( floor( pixScales.x * position.xyz ) ),
			hash3D( floor( pixScales.y * position.xyz ) )
		);
		float lerpFactor = fract( log2( pixScale ) );
		float x = ( 1.0 - lerpFactor ) * alpha.x + lerpFactor * alpha.y;
		float a = min( lerpFactor, 1.0 - lerpFactor );
		vec3 cases = vec3(
			x * x / ( 2.0 * a * ( 1.0 - a ) ),
			( x - 0.5 * a ) / ( 1.0 - a ),
			1.0 - ( ( 1.0 - x ) * ( 1.0 - x ) / ( 2.0 * a * ( 1.0 - a ) ) )
		);
		float threshold = ( x < ( 1.0 - a ) )
			? ( ( x < a ) ? cases.x : cases.y )
			: cases.z;
		return clamp( threshold , 1.0e-6, 1.0 );
	}
#endif`,cb=`#ifdef USE_ALPHAMAP
	diffuseColor.a *= texture2D( alphaMap, vAlphaMapUv ).g;
#endif`,ub=`#ifdef USE_ALPHAMAP
	uniform sampler2D alphaMap;
#endif`,fb=`#ifdef USE_ALPHATEST
	#ifdef ALPHA_TO_COVERAGE
	diffuseColor.a = smoothstep( alphaTest, alphaTest + fwidth( diffuseColor.a ), diffuseColor.a );
	if ( diffuseColor.a == 0.0 ) discard;
	#else
	if ( diffuseColor.a < alphaTest ) discard;
	#endif
#endif`,hb=`#ifdef USE_ALPHATEST
	uniform float alphaTest;
#endif`,db=`#ifdef USE_AOMAP
	float ambientOcclusion = ( texture2D( aoMap, vAoMapUv ).r - 1.0 ) * aoMapIntensity + 1.0;
	reflectedLight.indirectDiffuse *= ambientOcclusion;
	#if defined( USE_CLEARCOAT ) 
		clearcoatSpecularIndirect *= ambientOcclusion;
	#endif
	#if defined( USE_SHEEN ) 
		sheenSpecularIndirect *= ambientOcclusion;
	#endif
	#if defined( USE_ENVMAP ) && defined( STANDARD )
		float dotNV = saturate( dot( geometryNormal, geometryViewDir ) );
		reflectedLight.indirectSpecular *= computeSpecularOcclusion( dotNV, ambientOcclusion, material.roughness );
	#endif
#endif`,pb=`#ifdef USE_AOMAP
	uniform sampler2D aoMap;
	uniform float aoMapIntensity;
#endif`,mb=`#ifdef USE_BATCHING
	#if ! defined( GL_ANGLE_multi_draw )
	#define gl_DrawID _gl_DrawID
	uniform int _gl_DrawID;
	#endif
	uniform highp sampler2D batchingTexture;
	uniform highp usampler2D batchingIdTexture;
	mat4 getBatchingMatrix( const in float i ) {
		int size = textureSize( batchingTexture, 0 ).x;
		int j = int( i ) * 4;
		int x = j % size;
		int y = j / size;
		vec4 v1 = texelFetch( batchingTexture, ivec2( x, y ), 0 );
		vec4 v2 = texelFetch( batchingTexture, ivec2( x + 1, y ), 0 );
		vec4 v3 = texelFetch( batchingTexture, ivec2( x + 2, y ), 0 );
		vec4 v4 = texelFetch( batchingTexture, ivec2( x + 3, y ), 0 );
		return mat4( v1, v2, v3, v4 );
	}
	float getIndirectIndex( const in int i ) {
		int size = textureSize( batchingIdTexture, 0 ).x;
		int x = i % size;
		int y = i / size;
		return float( texelFetch( batchingIdTexture, ivec2( x, y ), 0 ).r );
	}
#endif
#ifdef USE_BATCHING_COLOR
	uniform sampler2D batchingColorTexture;
	vec3 getBatchingColor( const in float i ) {
		int size = textureSize( batchingColorTexture, 0 ).x;
		int j = int( i );
		int x = j % size;
		int y = j / size;
		return texelFetch( batchingColorTexture, ivec2( x, y ), 0 ).rgb;
	}
#endif`,gb=`#ifdef USE_BATCHING
	mat4 batchingMatrix = getBatchingMatrix( getIndirectIndex( gl_DrawID ) );
#endif`,_b=`vec3 transformed = vec3( position );
#ifdef USE_ALPHAHASH
	vPosition = vec3( position );
#endif`,vb=`vec3 objectNormal = vec3( normal );
#ifdef USE_TANGENT
	vec3 objectTangent = vec3( tangent.xyz );
#endif`,xb=`float G_BlinnPhong_Implicit( ) {
	return 0.25;
}
float D_BlinnPhong( const in float shininess, const in float dotNH ) {
	return RECIPROCAL_PI * ( shininess * 0.5 + 1.0 ) * pow( dotNH, shininess );
}
vec3 BRDF_BlinnPhong( const in vec3 lightDir, const in vec3 viewDir, const in vec3 normal, const in vec3 specularColor, const in float shininess ) {
	vec3 halfDir = normalize( lightDir + viewDir );
	float dotNH = saturate( dot( normal, halfDir ) );
	float dotVH = saturate( dot( viewDir, halfDir ) );
	vec3 F = F_Schlick( specularColor, 1.0, dotVH );
	float G = G_BlinnPhong_Implicit( );
	float D = D_BlinnPhong( shininess, dotNH );
	return F * ( G * D );
} // validated`,Sb=`#ifdef USE_IRIDESCENCE
	const mat3 XYZ_TO_REC709 = mat3(
		 3.2404542, -0.9692660,  0.0556434,
		-1.5371385,  1.8760108, -0.2040259,
		-0.4985314,  0.0415560,  1.0572252
	);
	vec3 Fresnel0ToIor( vec3 fresnel0 ) {
		vec3 sqrtF0 = sqrt( fresnel0 );
		return ( vec3( 1.0 ) + sqrtF0 ) / ( vec3( 1.0 ) - sqrtF0 );
	}
	vec3 IorToFresnel0( vec3 transmittedIor, float incidentIor ) {
		return pow2( ( transmittedIor - vec3( incidentIor ) ) / ( transmittedIor + vec3( incidentIor ) ) );
	}
	float IorToFresnel0( float transmittedIor, float incidentIor ) {
		return pow2( ( transmittedIor - incidentIor ) / ( transmittedIor + incidentIor ));
	}
	vec3 evalSensitivity( float OPD, vec3 shift ) {
		float phase = 2.0 * PI * OPD * 1.0e-9;
		vec3 val = vec3( 5.4856e-13, 4.4201e-13, 5.2481e-13 );
		vec3 pos = vec3( 1.6810e+06, 1.7953e+06, 2.2084e+06 );
		vec3 var = vec3( 4.3278e+09, 9.3046e+09, 6.6121e+09 );
		vec3 xyz = val * sqrt( 2.0 * PI * var ) * cos( pos * phase + shift ) * exp( - pow2( phase ) * var );
		xyz.x += 9.7470e-14 * sqrt( 2.0 * PI * 4.5282e+09 ) * cos( 2.2399e+06 * phase + shift[ 0 ] ) * exp( - 4.5282e+09 * pow2( phase ) );
		xyz /= 1.0685e-7;
		vec3 rgb = XYZ_TO_REC709 * xyz;
		return rgb;
	}
	vec3 evalIridescence( float outsideIOR, float eta2, float cosTheta1, float thinFilmThickness, vec3 baseF0 ) {
		vec3 I;
		float iridescenceIOR = mix( outsideIOR, eta2, smoothstep( 0.0, 0.03, thinFilmThickness ) );
		float sinTheta2Sq = pow2( outsideIOR / iridescenceIOR ) * ( 1.0 - pow2( cosTheta1 ) );
		float cosTheta2Sq = 1.0 - sinTheta2Sq;
		if ( cosTheta2Sq < 0.0 ) {
			return vec3( 1.0 );
		}
		float cosTheta2 = sqrt( cosTheta2Sq );
		float R0 = IorToFresnel0( iridescenceIOR, outsideIOR );
		float R12 = F_Schlick( R0, 1.0, cosTheta1 );
		float T121 = 1.0 - R12;
		float phi12 = 0.0;
		if ( iridescenceIOR < outsideIOR ) phi12 = PI;
		float phi21 = PI - phi12;
		vec3 baseIOR = Fresnel0ToIor( clamp( baseF0, 0.0, 0.9999 ) );		vec3 R1 = IorToFresnel0( baseIOR, iridescenceIOR );
		vec3 R23 = F_Schlick( R1, 1.0, cosTheta2 );
		vec3 phi23 = vec3( 0.0 );
		if ( baseIOR[ 0 ] < iridescenceIOR ) phi23[ 0 ] = PI;
		if ( baseIOR[ 1 ] < iridescenceIOR ) phi23[ 1 ] = PI;
		if ( baseIOR[ 2 ] < iridescenceIOR ) phi23[ 2 ] = PI;
		float OPD = 2.0 * iridescenceIOR * thinFilmThickness * cosTheta2;
		vec3 phi = vec3( phi21 ) + phi23;
		vec3 R123 = clamp( R12 * R23, 1e-5, 0.9999 );
		vec3 r123 = sqrt( R123 );
		vec3 Rs = pow2( T121 ) * R23 / ( vec3( 1.0 ) - R123 );
		vec3 C0 = R12 + Rs;
		I = C0;
		vec3 Cm = Rs - T121;
		for ( int m = 1; m <= 2; ++ m ) {
			Cm *= r123;
			vec3 Sm = 2.0 * evalSensitivity( float( m ) * OPD, float( m ) * phi );
			I += Cm * Sm;
		}
		return max( I, vec3( 0.0 ) );
	}
#endif`,yb=`#ifdef USE_BUMPMAP
	uniform sampler2D bumpMap;
	uniform float bumpScale;
	vec2 dHdxy_fwd() {
		vec2 dSTdx = dFdx( vBumpMapUv );
		vec2 dSTdy = dFdy( vBumpMapUv );
		float Hll = bumpScale * texture2D( bumpMap, vBumpMapUv ).x;
		float dBx = bumpScale * texture2D( bumpMap, vBumpMapUv + dSTdx ).x - Hll;
		float dBy = bumpScale * texture2D( bumpMap, vBumpMapUv + dSTdy ).x - Hll;
		return vec2( dBx, dBy );
	}
	vec3 perturbNormalArb( vec3 surf_pos, vec3 surf_norm, vec2 dHdxy, float faceDirection ) {
		vec3 vSigmaX = normalize( dFdx( surf_pos.xyz ) );
		vec3 vSigmaY = normalize( dFdy( surf_pos.xyz ) );
		vec3 vN = surf_norm;
		vec3 R1 = cross( vSigmaY, vN );
		vec3 R2 = cross( vN, vSigmaX );
		float fDet = dot( vSigmaX, R1 ) * faceDirection;
		vec3 vGrad = sign( fDet ) * ( dHdxy.x * R1 + dHdxy.y * R2 );
		return normalize( abs( fDet ) * surf_norm - vGrad );
	}
#endif`,Mb=`#if NUM_CLIPPING_PLANES > 0
	vec4 plane;
	#ifdef ALPHA_TO_COVERAGE
		float distanceToPlane, distanceGradient;
		float clipOpacity = 1.0;
		#pragma unroll_loop_start
		for ( int i = 0; i < UNION_CLIPPING_PLANES; i ++ ) {
			plane = clippingPlanes[ i ];
			distanceToPlane = - dot( vClipPosition, plane.xyz ) + plane.w;
			distanceGradient = fwidth( distanceToPlane ) / 2.0;
			clipOpacity *= smoothstep( - distanceGradient, distanceGradient, distanceToPlane );
			if ( clipOpacity == 0.0 ) discard;
		}
		#pragma unroll_loop_end
		#if UNION_CLIPPING_PLANES < NUM_CLIPPING_PLANES
			float unionClipOpacity = 1.0;
			#pragma unroll_loop_start
			for ( int i = UNION_CLIPPING_PLANES; i < NUM_CLIPPING_PLANES; i ++ ) {
				plane = clippingPlanes[ i ];
				distanceToPlane = - dot( vClipPosition, plane.xyz ) + plane.w;
				distanceGradient = fwidth( distanceToPlane ) / 2.0;
				unionClipOpacity *= 1.0 - smoothstep( - distanceGradient, distanceGradient, distanceToPlane );
			}
			#pragma unroll_loop_end
			clipOpacity *= 1.0 - unionClipOpacity;
		#endif
		diffuseColor.a *= clipOpacity;
		if ( diffuseColor.a == 0.0 ) discard;
	#else
		#pragma unroll_loop_start
		for ( int i = 0; i < UNION_CLIPPING_PLANES; i ++ ) {
			plane = clippingPlanes[ i ];
			if ( dot( vClipPosition, plane.xyz ) > plane.w ) discard;
		}
		#pragma unroll_loop_end
		#if UNION_CLIPPING_PLANES < NUM_CLIPPING_PLANES
			bool clipped = true;
			#pragma unroll_loop_start
			for ( int i = UNION_CLIPPING_PLANES; i < NUM_CLIPPING_PLANES; i ++ ) {
				plane = clippingPlanes[ i ];
				clipped = ( dot( vClipPosition, plane.xyz ) > plane.w ) && clipped;
			}
			#pragma unroll_loop_end
			if ( clipped ) discard;
		#endif
	#endif
#endif`,Eb=`#if NUM_CLIPPING_PLANES > 0
	varying vec3 vClipPosition;
	uniform vec4 clippingPlanes[ NUM_CLIPPING_PLANES ];
#endif`,Tb=`#if NUM_CLIPPING_PLANES > 0
	varying vec3 vClipPosition;
#endif`,bb=`#if NUM_CLIPPING_PLANES > 0
	vClipPosition = - mvPosition.xyz;
#endif`,Ab=`#if defined( USE_COLOR_ALPHA )
	diffuseColor *= vColor;
#elif defined( USE_COLOR )
	diffuseColor.rgb *= vColor;
#endif`,Rb=`#if defined( USE_COLOR_ALPHA )
	varying vec4 vColor;
#elif defined( USE_COLOR )
	varying vec3 vColor;
#endif`,Cb=`#if defined( USE_COLOR_ALPHA )
	varying vec4 vColor;
#elif defined( USE_COLOR ) || defined( USE_INSTANCING_COLOR ) || defined( USE_BATCHING_COLOR )
	varying vec3 vColor;
#endif`,wb=`#if defined( USE_COLOR_ALPHA )
	vColor = vec4( 1.0 );
#elif defined( USE_COLOR ) || defined( USE_INSTANCING_COLOR ) || defined( USE_BATCHING_COLOR )
	vColor = vec3( 1.0 );
#endif
#ifdef USE_COLOR
	vColor *= color;
#endif
#ifdef USE_INSTANCING_COLOR
	vColor.xyz *= instanceColor.xyz;
#endif
#ifdef USE_BATCHING_COLOR
	vec3 batchingColor = getBatchingColor( getIndirectIndex( gl_DrawID ) );
	vColor.xyz *= batchingColor.xyz;
#endif`,Db=`#define PI 3.141592653589793
#define PI2 6.283185307179586
#define PI_HALF 1.5707963267948966
#define RECIPROCAL_PI 0.3183098861837907
#define RECIPROCAL_PI2 0.15915494309189535
#define EPSILON 1e-6
#ifndef saturate
#define saturate( a ) clamp( a, 0.0, 1.0 )
#endif
#define whiteComplement( a ) ( 1.0 - saturate( a ) )
float pow2( const in float x ) { return x*x; }
vec3 pow2( const in vec3 x ) { return x*x; }
float pow3( const in float x ) { return x*x*x; }
float pow4( const in float x ) { float x2 = x*x; return x2*x2; }
float max3( const in vec3 v ) { return max( max( v.x, v.y ), v.z ); }
float average( const in vec3 v ) { return dot( v, vec3( 0.3333333 ) ); }
highp float rand( const in vec2 uv ) {
	const highp float a = 12.9898, b = 78.233, c = 43758.5453;
	highp float dt = dot( uv.xy, vec2( a,b ) ), sn = mod( dt, PI );
	return fract( sin( sn ) * c );
}
#ifdef HIGH_PRECISION
	float precisionSafeLength( vec3 v ) { return length( v ); }
#else
	float precisionSafeLength( vec3 v ) {
		float maxComponent = max3( abs( v ) );
		return length( v / maxComponent ) * maxComponent;
	}
#endif
struct IncidentLight {
	vec3 color;
	vec3 direction;
	bool visible;
};
struct ReflectedLight {
	vec3 directDiffuse;
	vec3 directSpecular;
	vec3 indirectDiffuse;
	vec3 indirectSpecular;
};
#ifdef USE_ALPHAHASH
	varying vec3 vPosition;
#endif
vec3 transformDirection( in vec3 dir, in mat4 matrix ) {
	return normalize( ( matrix * vec4( dir, 0.0 ) ).xyz );
}
vec3 inverseTransformDirection( in vec3 dir, in mat4 matrix ) {
	return normalize( ( vec4( dir, 0.0 ) * matrix ).xyz );
}
mat3 transposeMat3( const in mat3 m ) {
	mat3 tmp;
	tmp[ 0 ] = vec3( m[ 0 ].x, m[ 1 ].x, m[ 2 ].x );
	tmp[ 1 ] = vec3( m[ 0 ].y, m[ 1 ].y, m[ 2 ].y );
	tmp[ 2 ] = vec3( m[ 0 ].z, m[ 1 ].z, m[ 2 ].z );
	return tmp;
}
bool isPerspectiveMatrix( mat4 m ) {
	return m[ 2 ][ 3 ] == - 1.0;
}
vec2 equirectUv( in vec3 dir ) {
	float u = atan( dir.z, dir.x ) * RECIPROCAL_PI2 + 0.5;
	float v = asin( clamp( dir.y, - 1.0, 1.0 ) ) * RECIPROCAL_PI + 0.5;
	return vec2( u, v );
}
vec3 BRDF_Lambert( const in vec3 diffuseColor ) {
	return RECIPROCAL_PI * diffuseColor;
}
vec3 F_Schlick( const in vec3 f0, const in float f90, const in float dotVH ) {
	float fresnel = exp2( ( - 5.55473 * dotVH - 6.98316 ) * dotVH );
	return f0 * ( 1.0 - fresnel ) + ( f90 * fresnel );
}
float F_Schlick( const in float f0, const in float f90, const in float dotVH ) {
	float fresnel = exp2( ( - 5.55473 * dotVH - 6.98316 ) * dotVH );
	return f0 * ( 1.0 - fresnel ) + ( f90 * fresnel );
} // validated`,Ub=`#ifdef ENVMAP_TYPE_CUBE_UV
	#define cubeUV_minMipLevel 4.0
	#define cubeUV_minTileSize 16.0
	float getFace( vec3 direction ) {
		vec3 absDirection = abs( direction );
		float face = - 1.0;
		if ( absDirection.x > absDirection.z ) {
			if ( absDirection.x > absDirection.y )
				face = direction.x > 0.0 ? 0.0 : 3.0;
			else
				face = direction.y > 0.0 ? 1.0 : 4.0;
		} else {
			if ( absDirection.z > absDirection.y )
				face = direction.z > 0.0 ? 2.0 : 5.0;
			else
				face = direction.y > 0.0 ? 1.0 : 4.0;
		}
		return face;
	}
	vec2 getUV( vec3 direction, float face ) {
		vec2 uv;
		if ( face == 0.0 ) {
			uv = vec2( direction.z, direction.y ) / abs( direction.x );
		} else if ( face == 1.0 ) {
			uv = vec2( - direction.x, - direction.z ) / abs( direction.y );
		} else if ( face == 2.0 ) {
			uv = vec2( - direction.x, direction.y ) / abs( direction.z );
		} else if ( face == 3.0 ) {
			uv = vec2( - direction.z, direction.y ) / abs( direction.x );
		} else if ( face == 4.0 ) {
			uv = vec2( - direction.x, direction.z ) / abs( direction.y );
		} else {
			uv = vec2( direction.x, direction.y ) / abs( direction.z );
		}
		return 0.5 * ( uv + 1.0 );
	}
	vec3 bilinearCubeUV( sampler2D envMap, vec3 direction, float mipInt ) {
		float face = getFace( direction );
		float filterInt = max( cubeUV_minMipLevel - mipInt, 0.0 );
		mipInt = max( mipInt, cubeUV_minMipLevel );
		float faceSize = exp2( mipInt );
		highp vec2 uv = getUV( direction, face ) * ( faceSize - 2.0 ) + 1.0;
		if ( face > 2.0 ) {
			uv.y += faceSize;
			face -= 3.0;
		}
		uv.x += face * faceSize;
		uv.x += filterInt * 3.0 * cubeUV_minTileSize;
		uv.y += 4.0 * ( exp2( CUBEUV_MAX_MIP ) - faceSize );
		uv.x *= CUBEUV_TEXEL_WIDTH;
		uv.y *= CUBEUV_TEXEL_HEIGHT;
		#ifdef texture2DGradEXT
			return texture2DGradEXT( envMap, uv, vec2( 0.0 ), vec2( 0.0 ) ).rgb;
		#else
			return texture2D( envMap, uv ).rgb;
		#endif
	}
	#define cubeUV_r0 1.0
	#define cubeUV_m0 - 2.0
	#define cubeUV_r1 0.8
	#define cubeUV_m1 - 1.0
	#define cubeUV_r4 0.4
	#define cubeUV_m4 2.0
	#define cubeUV_r5 0.305
	#define cubeUV_m5 3.0
	#define cubeUV_r6 0.21
	#define cubeUV_m6 4.0
	float roughnessToMip( float roughness ) {
		float mip = 0.0;
		if ( roughness >= cubeUV_r1 ) {
			mip = ( cubeUV_r0 - roughness ) * ( cubeUV_m1 - cubeUV_m0 ) / ( cubeUV_r0 - cubeUV_r1 ) + cubeUV_m0;
		} else if ( roughness >= cubeUV_r4 ) {
			mip = ( cubeUV_r1 - roughness ) * ( cubeUV_m4 - cubeUV_m1 ) / ( cubeUV_r1 - cubeUV_r4 ) + cubeUV_m1;
		} else if ( roughness >= cubeUV_r5 ) {
			mip = ( cubeUV_r4 - roughness ) * ( cubeUV_m5 - cubeUV_m4 ) / ( cubeUV_r4 - cubeUV_r5 ) + cubeUV_m4;
		} else if ( roughness >= cubeUV_r6 ) {
			mip = ( cubeUV_r5 - roughness ) * ( cubeUV_m6 - cubeUV_m5 ) / ( cubeUV_r5 - cubeUV_r6 ) + cubeUV_m5;
		} else {
			mip = - 2.0 * log2( 1.16 * roughness );		}
		return mip;
	}
	vec4 textureCubeUV( sampler2D envMap, vec3 sampleDir, float roughness ) {
		float mip = clamp( roughnessToMip( roughness ), cubeUV_m0, CUBEUV_MAX_MIP );
		float mipF = fract( mip );
		float mipInt = floor( mip );
		vec3 color0 = bilinearCubeUV( envMap, sampleDir, mipInt );
		if ( mipF == 0.0 ) {
			return vec4( color0, 1.0 );
		} else {
			vec3 color1 = bilinearCubeUV( envMap, sampleDir, mipInt + 1.0 );
			return vec4( mix( color0, color1, mipF ), 1.0 );
		}
	}
#endif`,Nb=`vec3 transformedNormal = objectNormal;
#ifdef USE_TANGENT
	vec3 transformedTangent = objectTangent;
#endif
#ifdef USE_BATCHING
	mat3 bm = mat3( batchingMatrix );
	transformedNormal /= vec3( dot( bm[ 0 ], bm[ 0 ] ), dot( bm[ 1 ], bm[ 1 ] ), dot( bm[ 2 ], bm[ 2 ] ) );
	transformedNormal = bm * transformedNormal;
	#ifdef USE_TANGENT
		transformedTangent = bm * transformedTangent;
	#endif
#endif
#ifdef USE_INSTANCING
	mat3 im = mat3( instanceMatrix );
	transformedNormal /= vec3( dot( im[ 0 ], im[ 0 ] ), dot( im[ 1 ], im[ 1 ] ), dot( im[ 2 ], im[ 2 ] ) );
	transformedNormal = im * transformedNormal;
	#ifdef USE_TANGENT
		transformedTangent = im * transformedTangent;
	#endif
#endif
transformedNormal = normalMatrix * transformedNormal;
#ifdef FLIP_SIDED
	transformedNormal = - transformedNormal;
#endif
#ifdef USE_TANGENT
	transformedTangent = ( modelViewMatrix * vec4( transformedTangent, 0.0 ) ).xyz;
	#ifdef FLIP_SIDED
		transformedTangent = - transformedTangent;
	#endif
#endif`,Lb=`#ifdef USE_DISPLACEMENTMAP
	uniform sampler2D displacementMap;
	uniform float displacementScale;
	uniform float displacementBias;
#endif`,Ob=`#ifdef USE_DISPLACEMENTMAP
	transformed += normalize( objectNormal ) * ( texture2D( displacementMap, vDisplacementMapUv ).x * displacementScale + displacementBias );
#endif`,Pb=`#ifdef USE_EMISSIVEMAP
	vec4 emissiveColor = texture2D( emissiveMap, vEmissiveMapUv );
	#ifdef DECODE_VIDEO_TEXTURE_EMISSIVE
		emissiveColor = sRGBTransferEOTF( emissiveColor );
	#endif
	totalEmissiveRadiance *= emissiveColor.rgb;
#endif`,zb=`#ifdef USE_EMISSIVEMAP
	uniform sampler2D emissiveMap;
#endif`,Ib="gl_FragColor = linearToOutputTexel( gl_FragColor );",Bb=`vec4 LinearTransferOETF( in vec4 value ) {
	return value;
}
vec4 sRGBTransferEOTF( in vec4 value ) {
	return vec4( mix( pow( value.rgb * 0.9478672986 + vec3( 0.0521327014 ), vec3( 2.4 ) ), value.rgb * 0.0773993808, vec3( lessThanEqual( value.rgb, vec3( 0.04045 ) ) ) ), value.a );
}
vec4 sRGBTransferOETF( in vec4 value ) {
	return vec4( mix( pow( value.rgb, vec3( 0.41666 ) ) * 1.055 - vec3( 0.055 ), value.rgb * 12.92, vec3( lessThanEqual( value.rgb, vec3( 0.0031308 ) ) ) ), value.a );
}`,Fb=`#ifdef USE_ENVMAP
	#ifdef ENV_WORLDPOS
		vec3 cameraToFrag;
		if ( isOrthographic ) {
			cameraToFrag = normalize( vec3( - viewMatrix[ 0 ][ 2 ], - viewMatrix[ 1 ][ 2 ], - viewMatrix[ 2 ][ 2 ] ) );
		} else {
			cameraToFrag = normalize( vWorldPosition - cameraPosition );
		}
		vec3 worldNormal = inverseTransformDirection( normal, viewMatrix );
		#ifdef ENVMAP_MODE_REFLECTION
			vec3 reflectVec = reflect( cameraToFrag, worldNormal );
		#else
			vec3 reflectVec = refract( cameraToFrag, worldNormal, refractionRatio );
		#endif
	#else
		vec3 reflectVec = vReflect;
	#endif
	#ifdef ENVMAP_TYPE_CUBE
		vec4 envColor = textureCube( envMap, envMapRotation * vec3( flipEnvMap * reflectVec.x, reflectVec.yz ) );
	#else
		vec4 envColor = vec4( 0.0 );
	#endif
	#ifdef ENVMAP_BLENDING_MULTIPLY
		outgoingLight = mix( outgoingLight, outgoingLight * envColor.xyz, specularStrength * reflectivity );
	#elif defined( ENVMAP_BLENDING_MIX )
		outgoingLight = mix( outgoingLight, envColor.xyz, specularStrength * reflectivity );
	#elif defined( ENVMAP_BLENDING_ADD )
		outgoingLight += envColor.xyz * specularStrength * reflectivity;
	#endif
#endif`,Hb=`#ifdef USE_ENVMAP
	uniform float envMapIntensity;
	uniform float flipEnvMap;
	uniform mat3 envMapRotation;
	#ifdef ENVMAP_TYPE_CUBE
		uniform samplerCube envMap;
	#else
		uniform sampler2D envMap;
	#endif
	
#endif`,Gb=`#ifdef USE_ENVMAP
	uniform float reflectivity;
	#if defined( USE_BUMPMAP ) || defined( USE_NORMALMAP ) || defined( PHONG ) || defined( LAMBERT )
		#define ENV_WORLDPOS
	#endif
	#ifdef ENV_WORLDPOS
		varying vec3 vWorldPosition;
		uniform float refractionRatio;
	#else
		varying vec3 vReflect;
	#endif
#endif`,Vb=`#ifdef USE_ENVMAP
	#if defined( USE_BUMPMAP ) || defined( USE_NORMALMAP ) || defined( PHONG ) || defined( LAMBERT )
		#define ENV_WORLDPOS
	#endif
	#ifdef ENV_WORLDPOS
		
		varying vec3 vWorldPosition;
	#else
		varying vec3 vReflect;
		uniform float refractionRatio;
	#endif
#endif`,kb=`#ifdef USE_ENVMAP
	#ifdef ENV_WORLDPOS
		vWorldPosition = worldPosition.xyz;
	#else
		vec3 cameraToVertex;
		if ( isOrthographic ) {
			cameraToVertex = normalize( vec3( - viewMatrix[ 0 ][ 2 ], - viewMatrix[ 1 ][ 2 ], - viewMatrix[ 2 ][ 2 ] ) );
		} else {
			cameraToVertex = normalize( worldPosition.xyz - cameraPosition );
		}
		vec3 worldNormal = inverseTransformDirection( transformedNormal, viewMatrix );
		#ifdef ENVMAP_MODE_REFLECTION
			vReflect = reflect( cameraToVertex, worldNormal );
		#else
			vReflect = refract( cameraToVertex, worldNormal, refractionRatio );
		#endif
	#endif
#endif`,Xb=`#ifdef USE_FOG
	vFogDepth = - mvPosition.z;
#endif`,qb=`#ifdef USE_FOG
	varying float vFogDepth;
#endif`,Yb=`#ifdef USE_FOG
	#ifdef FOG_EXP2
		float fogFactor = 1.0 - exp( - fogDensity * fogDensity * vFogDepth * vFogDepth );
	#else
		float fogFactor = smoothstep( fogNear, fogFar, vFogDepth );
	#endif
	gl_FragColor.rgb = mix( gl_FragColor.rgb, fogColor, fogFactor );
#endif`,Wb=`#ifdef USE_FOG
	uniform vec3 fogColor;
	varying float vFogDepth;
	#ifdef FOG_EXP2
		uniform float fogDensity;
	#else
		uniform float fogNear;
		uniform float fogFar;
	#endif
#endif`,jb=`#ifdef USE_GRADIENTMAP
	uniform sampler2D gradientMap;
#endif
vec3 getGradientIrradiance( vec3 normal, vec3 lightDirection ) {
	float dotNL = dot( normal, lightDirection );
	vec2 coord = vec2( dotNL * 0.5 + 0.5, 0.0 );
	#ifdef USE_GRADIENTMAP
		return vec3( texture2D( gradientMap, coord ).r );
	#else
		vec2 fw = fwidth( coord ) * 0.5;
		return mix( vec3( 0.7 ), vec3( 1.0 ), smoothstep( 0.7 - fw.x, 0.7 + fw.x, coord.x ) );
	#endif
}`,Zb=`#ifdef USE_LIGHTMAP
	uniform sampler2D lightMap;
	uniform float lightMapIntensity;
#endif`,Kb=`LambertMaterial material;
material.diffuseColor = diffuseColor.rgb;
material.specularStrength = specularStrength;`,Qb=`varying vec3 vViewPosition;
struct LambertMaterial {
	vec3 diffuseColor;
	float specularStrength;
};
void RE_Direct_Lambert( const in IncidentLight directLight, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in LambertMaterial material, inout ReflectedLight reflectedLight ) {
	float dotNL = saturate( dot( geometryNormal, directLight.direction ) );
	vec3 irradiance = dotNL * directLight.color;
	reflectedLight.directDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );
}
void RE_IndirectDiffuse_Lambert( const in vec3 irradiance, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in LambertMaterial material, inout ReflectedLight reflectedLight ) {
	reflectedLight.indirectDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );
}
#define RE_Direct				RE_Direct_Lambert
#define RE_IndirectDiffuse		RE_IndirectDiffuse_Lambert`,Jb=`uniform bool receiveShadow;
uniform vec3 ambientLightColor;
#if defined( USE_LIGHT_PROBES )
	uniform vec3 lightProbe[ 9 ];
#endif
vec3 shGetIrradianceAt( in vec3 normal, in vec3 shCoefficients[ 9 ] ) {
	float x = normal.x, y = normal.y, z = normal.z;
	vec3 result = shCoefficients[ 0 ] * 0.886227;
	result += shCoefficients[ 1 ] * 2.0 * 0.511664 * y;
	result += shCoefficients[ 2 ] * 2.0 * 0.511664 * z;
	result += shCoefficients[ 3 ] * 2.0 * 0.511664 * x;
	result += shCoefficients[ 4 ] * 2.0 * 0.429043 * x * y;
	result += shCoefficients[ 5 ] * 2.0 * 0.429043 * y * z;
	result += shCoefficients[ 6 ] * ( 0.743125 * z * z - 0.247708 );
	result += shCoefficients[ 7 ] * 2.0 * 0.429043 * x * z;
	result += shCoefficients[ 8 ] * 0.429043 * ( x * x - y * y );
	return result;
}
vec3 getLightProbeIrradiance( const in vec3 lightProbe[ 9 ], const in vec3 normal ) {
	vec3 worldNormal = inverseTransformDirection( normal, viewMatrix );
	vec3 irradiance = shGetIrradianceAt( worldNormal, lightProbe );
	return irradiance;
}
vec3 getAmbientLightIrradiance( const in vec3 ambientLightColor ) {
	vec3 irradiance = ambientLightColor;
	return irradiance;
}
float getDistanceAttenuation( const in float lightDistance, const in float cutoffDistance, const in float decayExponent ) {
	float distanceFalloff = 1.0 / max( pow( lightDistance, decayExponent ), 0.01 );
	if ( cutoffDistance > 0.0 ) {
		distanceFalloff *= pow2( saturate( 1.0 - pow4( lightDistance / cutoffDistance ) ) );
	}
	return distanceFalloff;
}
float getSpotAttenuation( const in float coneCosine, const in float penumbraCosine, const in float angleCosine ) {
	return smoothstep( coneCosine, penumbraCosine, angleCosine );
}
#if NUM_DIR_LIGHTS > 0
	struct DirectionalLight {
		vec3 direction;
		vec3 color;
	};
	uniform DirectionalLight directionalLights[ NUM_DIR_LIGHTS ];
	void getDirectionalLightInfo( const in DirectionalLight directionalLight, out IncidentLight light ) {
		light.color = directionalLight.color;
		light.direction = directionalLight.direction;
		light.visible = true;
	}
#endif
#if NUM_POINT_LIGHTS > 0
	struct PointLight {
		vec3 position;
		vec3 color;
		float distance;
		float decay;
	};
	uniform PointLight pointLights[ NUM_POINT_LIGHTS ];
	void getPointLightInfo( const in PointLight pointLight, const in vec3 geometryPosition, out IncidentLight light ) {
		vec3 lVector = pointLight.position - geometryPosition;
		light.direction = normalize( lVector );
		float lightDistance = length( lVector );
		light.color = pointLight.color;
		light.color *= getDistanceAttenuation( lightDistance, pointLight.distance, pointLight.decay );
		light.visible = ( light.color != vec3( 0.0 ) );
	}
#endif
#if NUM_SPOT_LIGHTS > 0
	struct SpotLight {
		vec3 position;
		vec3 direction;
		vec3 color;
		float distance;
		float decay;
		float coneCos;
		float penumbraCos;
	};
	uniform SpotLight spotLights[ NUM_SPOT_LIGHTS ];
	void getSpotLightInfo( const in SpotLight spotLight, const in vec3 geometryPosition, out IncidentLight light ) {
		vec3 lVector = spotLight.position - geometryPosition;
		light.direction = normalize( lVector );
		float angleCos = dot( light.direction, spotLight.direction );
		float spotAttenuation = getSpotAttenuation( spotLight.coneCos, spotLight.penumbraCos, angleCos );
		if ( spotAttenuation > 0.0 ) {
			float lightDistance = length( lVector );
			light.color = spotLight.color * spotAttenuation;
			light.color *= getDistanceAttenuation( lightDistance, spotLight.distance, spotLight.decay );
			light.visible = ( light.color != vec3( 0.0 ) );
		} else {
			light.color = vec3( 0.0 );
			light.visible = false;
		}
	}
#endif
#if NUM_RECT_AREA_LIGHTS > 0
	struct RectAreaLight {
		vec3 color;
		vec3 position;
		vec3 halfWidth;
		vec3 halfHeight;
	};
	uniform sampler2D ltc_1;	uniform sampler2D ltc_2;
	uniform RectAreaLight rectAreaLights[ NUM_RECT_AREA_LIGHTS ];
#endif
#if NUM_HEMI_LIGHTS > 0
	struct HemisphereLight {
		vec3 direction;
		vec3 skyColor;
		vec3 groundColor;
	};
	uniform HemisphereLight hemisphereLights[ NUM_HEMI_LIGHTS ];
	vec3 getHemisphereLightIrradiance( const in HemisphereLight hemiLight, const in vec3 normal ) {
		float dotNL = dot( normal, hemiLight.direction );
		float hemiDiffuseWeight = 0.5 * dotNL + 0.5;
		vec3 irradiance = mix( hemiLight.groundColor, hemiLight.skyColor, hemiDiffuseWeight );
		return irradiance;
	}
#endif`,$b=`#ifdef USE_ENVMAP
	vec3 getIBLIrradiance( const in vec3 normal ) {
		#ifdef ENVMAP_TYPE_CUBE_UV
			vec3 worldNormal = inverseTransformDirection( normal, viewMatrix );
			vec4 envMapColor = textureCubeUV( envMap, envMapRotation * worldNormal, 1.0 );
			return PI * envMapColor.rgb * envMapIntensity;
		#else
			return vec3( 0.0 );
		#endif
	}
	vec3 getIBLRadiance( const in vec3 viewDir, const in vec3 normal, const in float roughness ) {
		#ifdef ENVMAP_TYPE_CUBE_UV
			vec3 reflectVec = reflect( - viewDir, normal );
			reflectVec = normalize( mix( reflectVec, normal, roughness * roughness) );
			reflectVec = inverseTransformDirection( reflectVec, viewMatrix );
			vec4 envMapColor = textureCubeUV( envMap, envMapRotation * reflectVec, roughness );
			return envMapColor.rgb * envMapIntensity;
		#else
			return vec3( 0.0 );
		#endif
	}
	#ifdef USE_ANISOTROPY
		vec3 getIBLAnisotropyRadiance( const in vec3 viewDir, const in vec3 normal, const in float roughness, const in vec3 bitangent, const in float anisotropy ) {
			#ifdef ENVMAP_TYPE_CUBE_UV
				vec3 bentNormal = cross( bitangent, viewDir );
				bentNormal = normalize( cross( bentNormal, bitangent ) );
				bentNormal = normalize( mix( bentNormal, normal, pow2( pow2( 1.0 - anisotropy * ( 1.0 - roughness ) ) ) ) );
				return getIBLRadiance( viewDir, bentNormal, roughness );
			#else
				return vec3( 0.0 );
			#endif
		}
	#endif
#endif`,t1=`ToonMaterial material;
material.diffuseColor = diffuseColor.rgb;`,e1=`varying vec3 vViewPosition;
struct ToonMaterial {
	vec3 diffuseColor;
};
void RE_Direct_Toon( const in IncidentLight directLight, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in ToonMaterial material, inout ReflectedLight reflectedLight ) {
	vec3 irradiance = getGradientIrradiance( geometryNormal, directLight.direction ) * directLight.color;
	reflectedLight.directDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );
}
void RE_IndirectDiffuse_Toon( const in vec3 irradiance, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in ToonMaterial material, inout ReflectedLight reflectedLight ) {
	reflectedLight.indirectDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );
}
#define RE_Direct				RE_Direct_Toon
#define RE_IndirectDiffuse		RE_IndirectDiffuse_Toon`,n1=`BlinnPhongMaterial material;
material.diffuseColor = diffuseColor.rgb;
material.specularColor = specular;
material.specularShininess = shininess;
material.specularStrength = specularStrength;`,i1=`varying vec3 vViewPosition;
struct BlinnPhongMaterial {
	vec3 diffuseColor;
	vec3 specularColor;
	float specularShininess;
	float specularStrength;
};
void RE_Direct_BlinnPhong( const in IncidentLight directLight, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in BlinnPhongMaterial material, inout ReflectedLight reflectedLight ) {
	float dotNL = saturate( dot( geometryNormal, directLight.direction ) );
	vec3 irradiance = dotNL * directLight.color;
	reflectedLight.directDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );
	reflectedLight.directSpecular += irradiance * BRDF_BlinnPhong( directLight.direction, geometryViewDir, geometryNormal, material.specularColor, material.specularShininess ) * material.specularStrength;
}
void RE_IndirectDiffuse_BlinnPhong( const in vec3 irradiance, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in BlinnPhongMaterial material, inout ReflectedLight reflectedLight ) {
	reflectedLight.indirectDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );
}
#define RE_Direct				RE_Direct_BlinnPhong
#define RE_IndirectDiffuse		RE_IndirectDiffuse_BlinnPhong`,a1=`PhysicalMaterial material;
material.diffuseColor = diffuseColor.rgb * ( 1.0 - metalnessFactor );
vec3 dxy = max( abs( dFdx( nonPerturbedNormal ) ), abs( dFdy( nonPerturbedNormal ) ) );
float geometryRoughness = max( max( dxy.x, dxy.y ), dxy.z );
material.roughness = max( roughnessFactor, 0.0525 );material.roughness += geometryRoughness;
material.roughness = min( material.roughness, 1.0 );
#ifdef IOR
	material.ior = ior;
	#ifdef USE_SPECULAR
		float specularIntensityFactor = specularIntensity;
		vec3 specularColorFactor = specularColor;
		#ifdef USE_SPECULAR_COLORMAP
			specularColorFactor *= texture2D( specularColorMap, vSpecularColorMapUv ).rgb;
		#endif
		#ifdef USE_SPECULAR_INTENSITYMAP
			specularIntensityFactor *= texture2D( specularIntensityMap, vSpecularIntensityMapUv ).a;
		#endif
		material.specularF90 = mix( specularIntensityFactor, 1.0, metalnessFactor );
	#else
		float specularIntensityFactor = 1.0;
		vec3 specularColorFactor = vec3( 1.0 );
		material.specularF90 = 1.0;
	#endif
	material.specularColor = mix( min( pow2( ( material.ior - 1.0 ) / ( material.ior + 1.0 ) ) * specularColorFactor, vec3( 1.0 ) ) * specularIntensityFactor, diffuseColor.rgb, metalnessFactor );
#else
	material.specularColor = mix( vec3( 0.04 ), diffuseColor.rgb, metalnessFactor );
	material.specularF90 = 1.0;
#endif
#ifdef USE_CLEARCOAT
	material.clearcoat = clearcoat;
	material.clearcoatRoughness = clearcoatRoughness;
	material.clearcoatF0 = vec3( 0.04 );
	material.clearcoatF90 = 1.0;
	#ifdef USE_CLEARCOATMAP
		material.clearcoat *= texture2D( clearcoatMap, vClearcoatMapUv ).x;
	#endif
	#ifdef USE_CLEARCOAT_ROUGHNESSMAP
		material.clearcoatRoughness *= texture2D( clearcoatRoughnessMap, vClearcoatRoughnessMapUv ).y;
	#endif
	material.clearcoat = saturate( material.clearcoat );	material.clearcoatRoughness = max( material.clearcoatRoughness, 0.0525 );
	material.clearcoatRoughness += geometryRoughness;
	material.clearcoatRoughness = min( material.clearcoatRoughness, 1.0 );
#endif
#ifdef USE_DISPERSION
	material.dispersion = dispersion;
#endif
#ifdef USE_IRIDESCENCE
	material.iridescence = iridescence;
	material.iridescenceIOR = iridescenceIOR;
	#ifdef USE_IRIDESCENCEMAP
		material.iridescence *= texture2D( iridescenceMap, vIridescenceMapUv ).r;
	#endif
	#ifdef USE_IRIDESCENCE_THICKNESSMAP
		material.iridescenceThickness = (iridescenceThicknessMaximum - iridescenceThicknessMinimum) * texture2D( iridescenceThicknessMap, vIridescenceThicknessMapUv ).g + iridescenceThicknessMinimum;
	#else
		material.iridescenceThickness = iridescenceThicknessMaximum;
	#endif
#endif
#ifdef USE_SHEEN
	material.sheenColor = sheenColor;
	#ifdef USE_SHEEN_COLORMAP
		material.sheenColor *= texture2D( sheenColorMap, vSheenColorMapUv ).rgb;
	#endif
	material.sheenRoughness = clamp( sheenRoughness, 0.07, 1.0 );
	#ifdef USE_SHEEN_ROUGHNESSMAP
		material.sheenRoughness *= texture2D( sheenRoughnessMap, vSheenRoughnessMapUv ).a;
	#endif
#endif
#ifdef USE_ANISOTROPY
	#ifdef USE_ANISOTROPYMAP
		mat2 anisotropyMat = mat2( anisotropyVector.x, anisotropyVector.y, - anisotropyVector.y, anisotropyVector.x );
		vec3 anisotropyPolar = texture2D( anisotropyMap, vAnisotropyMapUv ).rgb;
		vec2 anisotropyV = anisotropyMat * normalize( 2.0 * anisotropyPolar.rg - vec2( 1.0 ) ) * anisotropyPolar.b;
	#else
		vec2 anisotropyV = anisotropyVector;
	#endif
	material.anisotropy = length( anisotropyV );
	if( material.anisotropy == 0.0 ) {
		anisotropyV = vec2( 1.0, 0.0 );
	} else {
		anisotropyV /= material.anisotropy;
		material.anisotropy = saturate( material.anisotropy );
	}
	material.alphaT = mix( pow2( material.roughness ), 1.0, pow2( material.anisotropy ) );
	material.anisotropyT = tbn[ 0 ] * anisotropyV.x + tbn[ 1 ] * anisotropyV.y;
	material.anisotropyB = tbn[ 1 ] * anisotropyV.x - tbn[ 0 ] * anisotropyV.y;
#endif`,r1=`struct PhysicalMaterial {
	vec3 diffuseColor;
	float roughness;
	vec3 specularColor;
	float specularF90;
	float dispersion;
	#ifdef USE_CLEARCOAT
		float clearcoat;
		float clearcoatRoughness;
		vec3 clearcoatF0;
		float clearcoatF90;
	#endif
	#ifdef USE_IRIDESCENCE
		float iridescence;
		float iridescenceIOR;
		float iridescenceThickness;
		vec3 iridescenceFresnel;
		vec3 iridescenceF0;
	#endif
	#ifdef USE_SHEEN
		vec3 sheenColor;
		float sheenRoughness;
	#endif
	#ifdef IOR
		float ior;
	#endif
	#ifdef USE_TRANSMISSION
		float transmission;
		float transmissionAlpha;
		float thickness;
		float attenuationDistance;
		vec3 attenuationColor;
	#endif
	#ifdef USE_ANISOTROPY
		float anisotropy;
		float alphaT;
		vec3 anisotropyT;
		vec3 anisotropyB;
	#endif
};
vec3 clearcoatSpecularDirect = vec3( 0.0 );
vec3 clearcoatSpecularIndirect = vec3( 0.0 );
vec3 sheenSpecularDirect = vec3( 0.0 );
vec3 sheenSpecularIndirect = vec3(0.0 );
vec3 Schlick_to_F0( const in vec3 f, const in float f90, const in float dotVH ) {
    float x = clamp( 1.0 - dotVH, 0.0, 1.0 );
    float x2 = x * x;
    float x5 = clamp( x * x2 * x2, 0.0, 0.9999 );
    return ( f - vec3( f90 ) * x5 ) / ( 1.0 - x5 );
}
float V_GGX_SmithCorrelated( const in float alpha, const in float dotNL, const in float dotNV ) {
	float a2 = pow2( alpha );
	float gv = dotNL * sqrt( a2 + ( 1.0 - a2 ) * pow2( dotNV ) );
	float gl = dotNV * sqrt( a2 + ( 1.0 - a2 ) * pow2( dotNL ) );
	return 0.5 / max( gv + gl, EPSILON );
}
float D_GGX( const in float alpha, const in float dotNH ) {
	float a2 = pow2( alpha );
	float denom = pow2( dotNH ) * ( a2 - 1.0 ) + 1.0;
	return RECIPROCAL_PI * a2 / pow2( denom );
}
#ifdef USE_ANISOTROPY
	float V_GGX_SmithCorrelated_Anisotropic( const in float alphaT, const in float alphaB, const in float dotTV, const in float dotBV, const in float dotTL, const in float dotBL, const in float dotNV, const in float dotNL ) {
		float gv = dotNL * length( vec3( alphaT * dotTV, alphaB * dotBV, dotNV ) );
		float gl = dotNV * length( vec3( alphaT * dotTL, alphaB * dotBL, dotNL ) );
		float v = 0.5 / ( gv + gl );
		return saturate(v);
	}
	float D_GGX_Anisotropic( const in float alphaT, const in float alphaB, const in float dotNH, const in float dotTH, const in float dotBH ) {
		float a2 = alphaT * alphaB;
		highp vec3 v = vec3( alphaB * dotTH, alphaT * dotBH, a2 * dotNH );
		highp float v2 = dot( v, v );
		float w2 = a2 / v2;
		return RECIPROCAL_PI * a2 * pow2 ( w2 );
	}
#endif
#ifdef USE_CLEARCOAT
	vec3 BRDF_GGX_Clearcoat( const in vec3 lightDir, const in vec3 viewDir, const in vec3 normal, const in PhysicalMaterial material) {
		vec3 f0 = material.clearcoatF0;
		float f90 = material.clearcoatF90;
		float roughness = material.clearcoatRoughness;
		float alpha = pow2( roughness );
		vec3 halfDir = normalize( lightDir + viewDir );
		float dotNL = saturate( dot( normal, lightDir ) );
		float dotNV = saturate( dot( normal, viewDir ) );
		float dotNH = saturate( dot( normal, halfDir ) );
		float dotVH = saturate( dot( viewDir, halfDir ) );
		vec3 F = F_Schlick( f0, f90, dotVH );
		float V = V_GGX_SmithCorrelated( alpha, dotNL, dotNV );
		float D = D_GGX( alpha, dotNH );
		return F * ( V * D );
	}
#endif
vec3 BRDF_GGX( const in vec3 lightDir, const in vec3 viewDir, const in vec3 normal, const in PhysicalMaterial material ) {
	vec3 f0 = material.specularColor;
	float f90 = material.specularF90;
	float roughness = material.roughness;
	float alpha = pow2( roughness );
	vec3 halfDir = normalize( lightDir + viewDir );
	float dotNL = saturate( dot( normal, lightDir ) );
	float dotNV = saturate( dot( normal, viewDir ) );
	float dotNH = saturate( dot( normal, halfDir ) );
	float dotVH = saturate( dot( viewDir, halfDir ) );
	vec3 F = F_Schlick( f0, f90, dotVH );
	#ifdef USE_IRIDESCENCE
		F = mix( F, material.iridescenceFresnel, material.iridescence );
	#endif
	#ifdef USE_ANISOTROPY
		float dotTL = dot( material.anisotropyT, lightDir );
		float dotTV = dot( material.anisotropyT, viewDir );
		float dotTH = dot( material.anisotropyT, halfDir );
		float dotBL = dot( material.anisotropyB, lightDir );
		float dotBV = dot( material.anisotropyB, viewDir );
		float dotBH = dot( material.anisotropyB, halfDir );
		float V = V_GGX_SmithCorrelated_Anisotropic( material.alphaT, alpha, dotTV, dotBV, dotTL, dotBL, dotNV, dotNL );
		float D = D_GGX_Anisotropic( material.alphaT, alpha, dotNH, dotTH, dotBH );
	#else
		float V = V_GGX_SmithCorrelated( alpha, dotNL, dotNV );
		float D = D_GGX( alpha, dotNH );
	#endif
	return F * ( V * D );
}
vec2 LTC_Uv( const in vec3 N, const in vec3 V, const in float roughness ) {
	const float LUT_SIZE = 64.0;
	const float LUT_SCALE = ( LUT_SIZE - 1.0 ) / LUT_SIZE;
	const float LUT_BIAS = 0.5 / LUT_SIZE;
	float dotNV = saturate( dot( N, V ) );
	vec2 uv = vec2( roughness, sqrt( 1.0 - dotNV ) );
	uv = uv * LUT_SCALE + LUT_BIAS;
	return uv;
}
float LTC_ClippedSphereFormFactor( const in vec3 f ) {
	float l = length( f );
	return max( ( l * l + f.z ) / ( l + 1.0 ), 0.0 );
}
vec3 LTC_EdgeVectorFormFactor( const in vec3 v1, const in vec3 v2 ) {
	float x = dot( v1, v2 );
	float y = abs( x );
	float a = 0.8543985 + ( 0.4965155 + 0.0145206 * y ) * y;
	float b = 3.4175940 + ( 4.1616724 + y ) * y;
	float v = a / b;
	float theta_sintheta = ( x > 0.0 ) ? v : 0.5 * inversesqrt( max( 1.0 - x * x, 1e-7 ) ) - v;
	return cross( v1, v2 ) * theta_sintheta;
}
vec3 LTC_Evaluate( const in vec3 N, const in vec3 V, const in vec3 P, const in mat3 mInv, const in vec3 rectCoords[ 4 ] ) {
	vec3 v1 = rectCoords[ 1 ] - rectCoords[ 0 ];
	vec3 v2 = rectCoords[ 3 ] - rectCoords[ 0 ];
	vec3 lightNormal = cross( v1, v2 );
	if( dot( lightNormal, P - rectCoords[ 0 ] ) < 0.0 ) return vec3( 0.0 );
	vec3 T1, T2;
	T1 = normalize( V - N * dot( V, N ) );
	T2 = - cross( N, T1 );
	mat3 mat = mInv * transposeMat3( mat3( T1, T2, N ) );
	vec3 coords[ 4 ];
	coords[ 0 ] = mat * ( rectCoords[ 0 ] - P );
	coords[ 1 ] = mat * ( rectCoords[ 1 ] - P );
	coords[ 2 ] = mat * ( rectCoords[ 2 ] - P );
	coords[ 3 ] = mat * ( rectCoords[ 3 ] - P );
	coords[ 0 ] = normalize( coords[ 0 ] );
	coords[ 1 ] = normalize( coords[ 1 ] );
	coords[ 2 ] = normalize( coords[ 2 ] );
	coords[ 3 ] = normalize( coords[ 3 ] );
	vec3 vectorFormFactor = vec3( 0.0 );
	vectorFormFactor += LTC_EdgeVectorFormFactor( coords[ 0 ], coords[ 1 ] );
	vectorFormFactor += LTC_EdgeVectorFormFactor( coords[ 1 ], coords[ 2 ] );
	vectorFormFactor += LTC_EdgeVectorFormFactor( coords[ 2 ], coords[ 3 ] );
	vectorFormFactor += LTC_EdgeVectorFormFactor( coords[ 3 ], coords[ 0 ] );
	float result = LTC_ClippedSphereFormFactor( vectorFormFactor );
	return vec3( result );
}
#if defined( USE_SHEEN )
float D_Charlie( float roughness, float dotNH ) {
	float alpha = pow2( roughness );
	float invAlpha = 1.0 / alpha;
	float cos2h = dotNH * dotNH;
	float sin2h = max( 1.0 - cos2h, 0.0078125 );
	return ( 2.0 + invAlpha ) * pow( sin2h, invAlpha * 0.5 ) / ( 2.0 * PI );
}
float V_Neubelt( float dotNV, float dotNL ) {
	return saturate( 1.0 / ( 4.0 * ( dotNL + dotNV - dotNL * dotNV ) ) );
}
vec3 BRDF_Sheen( const in vec3 lightDir, const in vec3 viewDir, const in vec3 normal, vec3 sheenColor, const in float sheenRoughness ) {
	vec3 halfDir = normalize( lightDir + viewDir );
	float dotNL = saturate( dot( normal, lightDir ) );
	float dotNV = saturate( dot( normal, viewDir ) );
	float dotNH = saturate( dot( normal, halfDir ) );
	float D = D_Charlie( sheenRoughness, dotNH );
	float V = V_Neubelt( dotNV, dotNL );
	return sheenColor * ( D * V );
}
#endif
float IBLSheenBRDF( const in vec3 normal, const in vec3 viewDir, const in float roughness ) {
	float dotNV = saturate( dot( normal, viewDir ) );
	float r2 = roughness * roughness;
	float a = roughness < 0.25 ? -339.2 * r2 + 161.4 * roughness - 25.9 : -8.48 * r2 + 14.3 * roughness - 9.95;
	float b = roughness < 0.25 ? 44.0 * r2 - 23.7 * roughness + 3.26 : 1.97 * r2 - 3.27 * roughness + 0.72;
	float DG = exp( a * dotNV + b ) + ( roughness < 0.25 ? 0.0 : 0.1 * ( roughness - 0.25 ) );
	return saturate( DG * RECIPROCAL_PI );
}
vec2 DFGApprox( const in vec3 normal, const in vec3 viewDir, const in float roughness ) {
	float dotNV = saturate( dot( normal, viewDir ) );
	const vec4 c0 = vec4( - 1, - 0.0275, - 0.572, 0.022 );
	const vec4 c1 = vec4( 1, 0.0425, 1.04, - 0.04 );
	vec4 r = roughness * c0 + c1;
	float a004 = min( r.x * r.x, exp2( - 9.28 * dotNV ) ) * r.x + r.y;
	vec2 fab = vec2( - 1.04, 1.04 ) * a004 + r.zw;
	return fab;
}
vec3 EnvironmentBRDF( const in vec3 normal, const in vec3 viewDir, const in vec3 specularColor, const in float specularF90, const in float roughness ) {
	vec2 fab = DFGApprox( normal, viewDir, roughness );
	return specularColor * fab.x + specularF90 * fab.y;
}
#ifdef USE_IRIDESCENCE
void computeMultiscatteringIridescence( const in vec3 normal, const in vec3 viewDir, const in vec3 specularColor, const in float specularF90, const in float iridescence, const in vec3 iridescenceF0, const in float roughness, inout vec3 singleScatter, inout vec3 multiScatter ) {
#else
void computeMultiscattering( const in vec3 normal, const in vec3 viewDir, const in vec3 specularColor, const in float specularF90, const in float roughness, inout vec3 singleScatter, inout vec3 multiScatter ) {
#endif
	vec2 fab = DFGApprox( normal, viewDir, roughness );
	#ifdef USE_IRIDESCENCE
		vec3 Fr = mix( specularColor, iridescenceF0, iridescence );
	#else
		vec3 Fr = specularColor;
	#endif
	vec3 FssEss = Fr * fab.x + specularF90 * fab.y;
	float Ess = fab.x + fab.y;
	float Ems = 1.0 - Ess;
	vec3 Favg = Fr + ( 1.0 - Fr ) * 0.047619;	vec3 Fms = FssEss * Favg / ( 1.0 - Ems * Favg );
	singleScatter += FssEss;
	multiScatter += Fms * Ems;
}
#if NUM_RECT_AREA_LIGHTS > 0
	void RE_Direct_RectArea_Physical( const in RectAreaLight rectAreaLight, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in PhysicalMaterial material, inout ReflectedLight reflectedLight ) {
		vec3 normal = geometryNormal;
		vec3 viewDir = geometryViewDir;
		vec3 position = geometryPosition;
		vec3 lightPos = rectAreaLight.position;
		vec3 halfWidth = rectAreaLight.halfWidth;
		vec3 halfHeight = rectAreaLight.halfHeight;
		vec3 lightColor = rectAreaLight.color;
		float roughness = material.roughness;
		vec3 rectCoords[ 4 ];
		rectCoords[ 0 ] = lightPos + halfWidth - halfHeight;		rectCoords[ 1 ] = lightPos - halfWidth - halfHeight;
		rectCoords[ 2 ] = lightPos - halfWidth + halfHeight;
		rectCoords[ 3 ] = lightPos + halfWidth + halfHeight;
		vec2 uv = LTC_Uv( normal, viewDir, roughness );
		vec4 t1 = texture2D( ltc_1, uv );
		vec4 t2 = texture2D( ltc_2, uv );
		mat3 mInv = mat3(
			vec3( t1.x, 0, t1.y ),
			vec3(    0, 1,    0 ),
			vec3( t1.z, 0, t1.w )
		);
		vec3 fresnel = ( material.specularColor * t2.x + ( vec3( 1.0 ) - material.specularColor ) * t2.y );
		reflectedLight.directSpecular += lightColor * fresnel * LTC_Evaluate( normal, viewDir, position, mInv, rectCoords );
		reflectedLight.directDiffuse += lightColor * material.diffuseColor * LTC_Evaluate( normal, viewDir, position, mat3( 1.0 ), rectCoords );
	}
#endif
void RE_Direct_Physical( const in IncidentLight directLight, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in PhysicalMaterial material, inout ReflectedLight reflectedLight ) {
	float dotNL = saturate( dot( geometryNormal, directLight.direction ) );
	vec3 irradiance = dotNL * directLight.color;
	#ifdef USE_CLEARCOAT
		float dotNLcc = saturate( dot( geometryClearcoatNormal, directLight.direction ) );
		vec3 ccIrradiance = dotNLcc * directLight.color;
		clearcoatSpecularDirect += ccIrradiance * BRDF_GGX_Clearcoat( directLight.direction, geometryViewDir, geometryClearcoatNormal, material );
	#endif
	#ifdef USE_SHEEN
		sheenSpecularDirect += irradiance * BRDF_Sheen( directLight.direction, geometryViewDir, geometryNormal, material.sheenColor, material.sheenRoughness );
	#endif
	reflectedLight.directSpecular += irradiance * BRDF_GGX( directLight.direction, geometryViewDir, geometryNormal, material );
	reflectedLight.directDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );
}
void RE_IndirectDiffuse_Physical( const in vec3 irradiance, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in PhysicalMaterial material, inout ReflectedLight reflectedLight ) {
	reflectedLight.indirectDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );
}
void RE_IndirectSpecular_Physical( const in vec3 radiance, const in vec3 irradiance, const in vec3 clearcoatRadiance, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in PhysicalMaterial material, inout ReflectedLight reflectedLight) {
	#ifdef USE_CLEARCOAT
		clearcoatSpecularIndirect += clearcoatRadiance * EnvironmentBRDF( geometryClearcoatNormal, geometryViewDir, material.clearcoatF0, material.clearcoatF90, material.clearcoatRoughness );
	#endif
	#ifdef USE_SHEEN
		sheenSpecularIndirect += irradiance * material.sheenColor * IBLSheenBRDF( geometryNormal, geometryViewDir, material.sheenRoughness );
	#endif
	vec3 singleScattering = vec3( 0.0 );
	vec3 multiScattering = vec3( 0.0 );
	vec3 cosineWeightedIrradiance = irradiance * RECIPROCAL_PI;
	#ifdef USE_IRIDESCENCE
		computeMultiscatteringIridescence( geometryNormal, geometryViewDir, material.specularColor, material.specularF90, material.iridescence, material.iridescenceFresnel, material.roughness, singleScattering, multiScattering );
	#else
		computeMultiscattering( geometryNormal, geometryViewDir, material.specularColor, material.specularF90, material.roughness, singleScattering, multiScattering );
	#endif
	vec3 totalScattering = singleScattering + multiScattering;
	vec3 diffuse = material.diffuseColor * ( 1.0 - max( max( totalScattering.r, totalScattering.g ), totalScattering.b ) );
	reflectedLight.indirectSpecular += radiance * singleScattering;
	reflectedLight.indirectSpecular += multiScattering * cosineWeightedIrradiance;
	reflectedLight.indirectDiffuse += diffuse * cosineWeightedIrradiance;
}
#define RE_Direct				RE_Direct_Physical
#define RE_Direct_RectArea		RE_Direct_RectArea_Physical
#define RE_IndirectDiffuse		RE_IndirectDiffuse_Physical
#define RE_IndirectSpecular		RE_IndirectSpecular_Physical
float computeSpecularOcclusion( const in float dotNV, const in float ambientOcclusion, const in float roughness ) {
	return saturate( pow( dotNV + ambientOcclusion, exp2( - 16.0 * roughness - 1.0 ) ) - 1.0 + ambientOcclusion );
}`,s1=`
vec3 geometryPosition = - vViewPosition;
vec3 geometryNormal = normal;
vec3 geometryViewDir = ( isOrthographic ) ? vec3( 0, 0, 1 ) : normalize( vViewPosition );
vec3 geometryClearcoatNormal = vec3( 0.0 );
#ifdef USE_CLEARCOAT
	geometryClearcoatNormal = clearcoatNormal;
#endif
#ifdef USE_IRIDESCENCE
	float dotNVi = saturate( dot( normal, geometryViewDir ) );
	if ( material.iridescenceThickness == 0.0 ) {
		material.iridescence = 0.0;
	} else {
		material.iridescence = saturate( material.iridescence );
	}
	if ( material.iridescence > 0.0 ) {
		material.iridescenceFresnel = evalIridescence( 1.0, material.iridescenceIOR, dotNVi, material.iridescenceThickness, material.specularColor );
		material.iridescenceF0 = Schlick_to_F0( material.iridescenceFresnel, 1.0, dotNVi );
	}
#endif
IncidentLight directLight;
#if ( NUM_POINT_LIGHTS > 0 ) && defined( RE_Direct )
	PointLight pointLight;
	#if defined( USE_SHADOWMAP ) && NUM_POINT_LIGHT_SHADOWS > 0
	PointLightShadow pointLightShadow;
	#endif
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_POINT_LIGHTS; i ++ ) {
		pointLight = pointLights[ i ];
		getPointLightInfo( pointLight, geometryPosition, directLight );
		#if defined( USE_SHADOWMAP ) && ( UNROLLED_LOOP_INDEX < NUM_POINT_LIGHT_SHADOWS )
		pointLightShadow = pointLightShadows[ i ];
		directLight.color *= ( directLight.visible && receiveShadow ) ? getPointShadow( pointShadowMap[ i ], pointLightShadow.shadowMapSize, pointLightShadow.shadowIntensity, pointLightShadow.shadowBias, pointLightShadow.shadowRadius, vPointShadowCoord[ i ], pointLightShadow.shadowCameraNear, pointLightShadow.shadowCameraFar ) : 1.0;
		#endif
		RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
	}
	#pragma unroll_loop_end
#endif
#if ( NUM_SPOT_LIGHTS > 0 ) && defined( RE_Direct )
	SpotLight spotLight;
	vec4 spotColor;
	vec3 spotLightCoord;
	bool inSpotLightMap;
	#if defined( USE_SHADOWMAP ) && NUM_SPOT_LIGHT_SHADOWS > 0
	SpotLightShadow spotLightShadow;
	#endif
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_SPOT_LIGHTS; i ++ ) {
		spotLight = spotLights[ i ];
		getSpotLightInfo( spotLight, geometryPosition, directLight );
		#if ( UNROLLED_LOOP_INDEX < NUM_SPOT_LIGHT_SHADOWS_WITH_MAPS )
		#define SPOT_LIGHT_MAP_INDEX UNROLLED_LOOP_INDEX
		#elif ( UNROLLED_LOOP_INDEX < NUM_SPOT_LIGHT_SHADOWS )
		#define SPOT_LIGHT_MAP_INDEX NUM_SPOT_LIGHT_MAPS
		#else
		#define SPOT_LIGHT_MAP_INDEX ( UNROLLED_LOOP_INDEX - NUM_SPOT_LIGHT_SHADOWS + NUM_SPOT_LIGHT_SHADOWS_WITH_MAPS )
		#endif
		#if ( SPOT_LIGHT_MAP_INDEX < NUM_SPOT_LIGHT_MAPS )
			spotLightCoord = vSpotLightCoord[ i ].xyz / vSpotLightCoord[ i ].w;
			inSpotLightMap = all( lessThan( abs( spotLightCoord * 2. - 1. ), vec3( 1.0 ) ) );
			spotColor = texture2D( spotLightMap[ SPOT_LIGHT_MAP_INDEX ], spotLightCoord.xy );
			directLight.color = inSpotLightMap ? directLight.color * spotColor.rgb : directLight.color;
		#endif
		#undef SPOT_LIGHT_MAP_INDEX
		#if defined( USE_SHADOWMAP ) && ( UNROLLED_LOOP_INDEX < NUM_SPOT_LIGHT_SHADOWS )
		spotLightShadow = spotLightShadows[ i ];
		directLight.color *= ( directLight.visible && receiveShadow ) ? getShadow( spotShadowMap[ i ], spotLightShadow.shadowMapSize, spotLightShadow.shadowIntensity, spotLightShadow.shadowBias, spotLightShadow.shadowRadius, vSpotLightCoord[ i ] ) : 1.0;
		#endif
		RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
	}
	#pragma unroll_loop_end
#endif
#if ( NUM_DIR_LIGHTS > 0 ) && defined( RE_Direct )
	DirectionalLight directionalLight;
	#if defined( USE_SHADOWMAP ) && NUM_DIR_LIGHT_SHADOWS > 0
	DirectionalLightShadow directionalLightShadow;
	#endif
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_DIR_LIGHTS; i ++ ) {
		directionalLight = directionalLights[ i ];
		getDirectionalLightInfo( directionalLight, directLight );
		#if defined( USE_SHADOWMAP ) && ( UNROLLED_LOOP_INDEX < NUM_DIR_LIGHT_SHADOWS )
		directionalLightShadow = directionalLightShadows[ i ];
		directLight.color *= ( directLight.visible && receiveShadow ) ? getShadow( directionalShadowMap[ i ], directionalLightShadow.shadowMapSize, directionalLightShadow.shadowIntensity, directionalLightShadow.shadowBias, directionalLightShadow.shadowRadius, vDirectionalShadowCoord[ i ] ) : 1.0;
		#endif
		RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
	}
	#pragma unroll_loop_end
#endif
#if ( NUM_RECT_AREA_LIGHTS > 0 ) && defined( RE_Direct_RectArea )
	RectAreaLight rectAreaLight;
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_RECT_AREA_LIGHTS; i ++ ) {
		rectAreaLight = rectAreaLights[ i ];
		RE_Direct_RectArea( rectAreaLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
	}
	#pragma unroll_loop_end
#endif
#if defined( RE_IndirectDiffuse )
	vec3 iblIrradiance = vec3( 0.0 );
	vec3 irradiance = getAmbientLightIrradiance( ambientLightColor );
	#if defined( USE_LIGHT_PROBES )
		irradiance += getLightProbeIrradiance( lightProbe, geometryNormal );
	#endif
	#if ( NUM_HEMI_LIGHTS > 0 )
		#pragma unroll_loop_start
		for ( int i = 0; i < NUM_HEMI_LIGHTS; i ++ ) {
			irradiance += getHemisphereLightIrradiance( hemisphereLights[ i ], geometryNormal );
		}
		#pragma unroll_loop_end
	#endif
#endif
#if defined( RE_IndirectSpecular )
	vec3 radiance = vec3( 0.0 );
	vec3 clearcoatRadiance = vec3( 0.0 );
#endif`,o1=`#if defined( RE_IndirectDiffuse )
	#ifdef USE_LIGHTMAP
		vec4 lightMapTexel = texture2D( lightMap, vLightMapUv );
		vec3 lightMapIrradiance = lightMapTexel.rgb * lightMapIntensity;
		irradiance += lightMapIrradiance;
	#endif
	#if defined( USE_ENVMAP ) && defined( STANDARD ) && defined( ENVMAP_TYPE_CUBE_UV )
		iblIrradiance += getIBLIrradiance( geometryNormal );
	#endif
#endif
#if defined( USE_ENVMAP ) && defined( RE_IndirectSpecular )
	#ifdef USE_ANISOTROPY
		radiance += getIBLAnisotropyRadiance( geometryViewDir, geometryNormal, material.roughness, material.anisotropyB, material.anisotropy );
	#else
		radiance += getIBLRadiance( geometryViewDir, geometryNormal, material.roughness );
	#endif
	#ifdef USE_CLEARCOAT
		clearcoatRadiance += getIBLRadiance( geometryViewDir, geometryClearcoatNormal, material.clearcoatRoughness );
	#endif
#endif`,l1=`#if defined( RE_IndirectDiffuse )
	RE_IndirectDiffuse( irradiance, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
#endif
#if defined( RE_IndirectSpecular )
	RE_IndirectSpecular( radiance, iblIrradiance, clearcoatRadiance, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
#endif`,c1=`#if defined( USE_LOGDEPTHBUF )
	gl_FragDepth = vIsPerspective == 0.0 ? gl_FragCoord.z : log2( vFragDepth ) * logDepthBufFC * 0.5;
#endif`,u1=`#if defined( USE_LOGDEPTHBUF )
	uniform float logDepthBufFC;
	varying float vFragDepth;
	varying float vIsPerspective;
#endif`,f1=`#ifdef USE_LOGDEPTHBUF
	varying float vFragDepth;
	varying float vIsPerspective;
#endif`,h1=`#ifdef USE_LOGDEPTHBUF
	vFragDepth = 1.0 + gl_Position.w;
	vIsPerspective = float( isPerspectiveMatrix( projectionMatrix ) );
#endif`,d1=`#ifdef USE_MAP
	vec4 sampledDiffuseColor = texture2D( map, vMapUv );
	#ifdef DECODE_VIDEO_TEXTURE
		sampledDiffuseColor = sRGBTransferEOTF( sampledDiffuseColor );
	#endif
	diffuseColor *= sampledDiffuseColor;
#endif`,p1=`#ifdef USE_MAP
	uniform sampler2D map;
#endif`,m1=`#if defined( USE_MAP ) || defined( USE_ALPHAMAP )
	#if defined( USE_POINTS_UV )
		vec2 uv = vUv;
	#else
		vec2 uv = ( uvTransform * vec3( gl_PointCoord.x, 1.0 - gl_PointCoord.y, 1 ) ).xy;
	#endif
#endif
#ifdef USE_MAP
	diffuseColor *= texture2D( map, uv );
#endif
#ifdef USE_ALPHAMAP
	diffuseColor.a *= texture2D( alphaMap, uv ).g;
#endif`,g1=`#if defined( USE_POINTS_UV )
	varying vec2 vUv;
#else
	#if defined( USE_MAP ) || defined( USE_ALPHAMAP )
		uniform mat3 uvTransform;
	#endif
#endif
#ifdef USE_MAP
	uniform sampler2D map;
#endif
#ifdef USE_ALPHAMAP
	uniform sampler2D alphaMap;
#endif`,_1=`float metalnessFactor = metalness;
#ifdef USE_METALNESSMAP
	vec4 texelMetalness = texture2D( metalnessMap, vMetalnessMapUv );
	metalnessFactor *= texelMetalness.b;
#endif`,v1=`#ifdef USE_METALNESSMAP
	uniform sampler2D metalnessMap;
#endif`,x1=`#ifdef USE_INSTANCING_MORPH
	float morphTargetInfluences[ MORPHTARGETS_COUNT ];
	float morphTargetBaseInfluence = texelFetch( morphTexture, ivec2( 0, gl_InstanceID ), 0 ).r;
	for ( int i = 0; i < MORPHTARGETS_COUNT; i ++ ) {
		morphTargetInfluences[i] =  texelFetch( morphTexture, ivec2( i + 1, gl_InstanceID ), 0 ).r;
	}
#endif`,S1=`#if defined( USE_MORPHCOLORS )
	vColor *= morphTargetBaseInfluence;
	for ( int i = 0; i < MORPHTARGETS_COUNT; i ++ ) {
		#if defined( USE_COLOR_ALPHA )
			if ( morphTargetInfluences[ i ] != 0.0 ) vColor += getMorph( gl_VertexID, i, 2 ) * morphTargetInfluences[ i ];
		#elif defined( USE_COLOR )
			if ( morphTargetInfluences[ i ] != 0.0 ) vColor += getMorph( gl_VertexID, i, 2 ).rgb * morphTargetInfluences[ i ];
		#endif
	}
#endif`,y1=`#ifdef USE_MORPHNORMALS
	objectNormal *= morphTargetBaseInfluence;
	for ( int i = 0; i < MORPHTARGETS_COUNT; i ++ ) {
		if ( morphTargetInfluences[ i ] != 0.0 ) objectNormal += getMorph( gl_VertexID, i, 1 ).xyz * morphTargetInfluences[ i ];
	}
#endif`,M1=`#ifdef USE_MORPHTARGETS
	#ifndef USE_INSTANCING_MORPH
		uniform float morphTargetBaseInfluence;
		uniform float morphTargetInfluences[ MORPHTARGETS_COUNT ];
	#endif
	uniform sampler2DArray morphTargetsTexture;
	uniform ivec2 morphTargetsTextureSize;
	vec4 getMorph( const in int vertexIndex, const in int morphTargetIndex, const in int offset ) {
		int texelIndex = vertexIndex * MORPHTARGETS_TEXTURE_STRIDE + offset;
		int y = texelIndex / morphTargetsTextureSize.x;
		int x = texelIndex - y * morphTargetsTextureSize.x;
		ivec3 morphUV = ivec3( x, y, morphTargetIndex );
		return texelFetch( morphTargetsTexture, morphUV, 0 );
	}
#endif`,E1=`#ifdef USE_MORPHTARGETS
	transformed *= morphTargetBaseInfluence;
	for ( int i = 0; i < MORPHTARGETS_COUNT; i ++ ) {
		if ( morphTargetInfluences[ i ] != 0.0 ) transformed += getMorph( gl_VertexID, i, 0 ).xyz * morphTargetInfluences[ i ];
	}
#endif`,T1=`float faceDirection = gl_FrontFacing ? 1.0 : - 1.0;
#ifdef FLAT_SHADED
	vec3 fdx = dFdx( vViewPosition );
	vec3 fdy = dFdy( vViewPosition );
	vec3 normal = normalize( cross( fdx, fdy ) );
#else
	vec3 normal = normalize( vNormal );
	#ifdef DOUBLE_SIDED
		normal *= faceDirection;
	#endif
#endif
#if defined( USE_NORMALMAP_TANGENTSPACE ) || defined( USE_CLEARCOAT_NORMALMAP ) || defined( USE_ANISOTROPY )
	#ifdef USE_TANGENT
		mat3 tbn = mat3( normalize( vTangent ), normalize( vBitangent ), normal );
	#else
		mat3 tbn = getTangentFrame( - vViewPosition, normal,
		#if defined( USE_NORMALMAP )
			vNormalMapUv
		#elif defined( USE_CLEARCOAT_NORMALMAP )
			vClearcoatNormalMapUv
		#else
			vUv
		#endif
		);
	#endif
	#if defined( DOUBLE_SIDED ) && ! defined( FLAT_SHADED )
		tbn[0] *= faceDirection;
		tbn[1] *= faceDirection;
	#endif
#endif
#ifdef USE_CLEARCOAT_NORMALMAP
	#ifdef USE_TANGENT
		mat3 tbn2 = mat3( normalize( vTangent ), normalize( vBitangent ), normal );
	#else
		mat3 tbn2 = getTangentFrame( - vViewPosition, normal, vClearcoatNormalMapUv );
	#endif
	#if defined( DOUBLE_SIDED ) && ! defined( FLAT_SHADED )
		tbn2[0] *= faceDirection;
		tbn2[1] *= faceDirection;
	#endif
#endif
vec3 nonPerturbedNormal = normal;`,b1=`#ifdef USE_NORMALMAP_OBJECTSPACE
	normal = texture2D( normalMap, vNormalMapUv ).xyz * 2.0 - 1.0;
	#ifdef FLIP_SIDED
		normal = - normal;
	#endif
	#ifdef DOUBLE_SIDED
		normal = normal * faceDirection;
	#endif
	normal = normalize( normalMatrix * normal );
#elif defined( USE_NORMALMAP_TANGENTSPACE )
	vec3 mapN = texture2D( normalMap, vNormalMapUv ).xyz * 2.0 - 1.0;
	mapN.xy *= normalScale;
	normal = normalize( tbn * mapN );
#elif defined( USE_BUMPMAP )
	normal = perturbNormalArb( - vViewPosition, normal, dHdxy_fwd(), faceDirection );
#endif`,A1=`#ifndef FLAT_SHADED
	varying vec3 vNormal;
	#ifdef USE_TANGENT
		varying vec3 vTangent;
		varying vec3 vBitangent;
	#endif
#endif`,R1=`#ifndef FLAT_SHADED
	varying vec3 vNormal;
	#ifdef USE_TANGENT
		varying vec3 vTangent;
		varying vec3 vBitangent;
	#endif
#endif`,C1=`#ifndef FLAT_SHADED
	vNormal = normalize( transformedNormal );
	#ifdef USE_TANGENT
		vTangent = normalize( transformedTangent );
		vBitangent = normalize( cross( vNormal, vTangent ) * tangent.w );
	#endif
#endif`,w1=`#ifdef USE_NORMALMAP
	uniform sampler2D normalMap;
	uniform vec2 normalScale;
#endif
#ifdef USE_NORMALMAP_OBJECTSPACE
	uniform mat3 normalMatrix;
#endif
#if ! defined ( USE_TANGENT ) && ( defined ( USE_NORMALMAP_TANGENTSPACE ) || defined ( USE_CLEARCOAT_NORMALMAP ) || defined( USE_ANISOTROPY ) )
	mat3 getTangentFrame( vec3 eye_pos, vec3 surf_norm, vec2 uv ) {
		vec3 q0 = dFdx( eye_pos.xyz );
		vec3 q1 = dFdy( eye_pos.xyz );
		vec2 st0 = dFdx( uv.st );
		vec2 st1 = dFdy( uv.st );
		vec3 N = surf_norm;
		vec3 q1perp = cross( q1, N );
		vec3 q0perp = cross( N, q0 );
		vec3 T = q1perp * st0.x + q0perp * st1.x;
		vec3 B = q1perp * st0.y + q0perp * st1.y;
		float det = max( dot( T, T ), dot( B, B ) );
		float scale = ( det == 0.0 ) ? 0.0 : inversesqrt( det );
		return mat3( T * scale, B * scale, N );
	}
#endif`,D1=`#ifdef USE_CLEARCOAT
	vec3 clearcoatNormal = nonPerturbedNormal;
#endif`,U1=`#ifdef USE_CLEARCOAT_NORMALMAP
	vec3 clearcoatMapN = texture2D( clearcoatNormalMap, vClearcoatNormalMapUv ).xyz * 2.0 - 1.0;
	clearcoatMapN.xy *= clearcoatNormalScale;
	clearcoatNormal = normalize( tbn2 * clearcoatMapN );
#endif`,N1=`#ifdef USE_CLEARCOATMAP
	uniform sampler2D clearcoatMap;
#endif
#ifdef USE_CLEARCOAT_NORMALMAP
	uniform sampler2D clearcoatNormalMap;
	uniform vec2 clearcoatNormalScale;
#endif
#ifdef USE_CLEARCOAT_ROUGHNESSMAP
	uniform sampler2D clearcoatRoughnessMap;
#endif`,L1=`#ifdef USE_IRIDESCENCEMAP
	uniform sampler2D iridescenceMap;
#endif
#ifdef USE_IRIDESCENCE_THICKNESSMAP
	uniform sampler2D iridescenceThicknessMap;
#endif`,O1=`#ifdef OPAQUE
diffuseColor.a = 1.0;
#endif
#ifdef USE_TRANSMISSION
diffuseColor.a *= material.transmissionAlpha;
#endif
gl_FragColor = vec4( outgoingLight, diffuseColor.a );`,P1=`vec3 packNormalToRGB( const in vec3 normal ) {
	return normalize( normal ) * 0.5 + 0.5;
}
vec3 unpackRGBToNormal( const in vec3 rgb ) {
	return 2.0 * rgb.xyz - 1.0;
}
const float PackUpscale = 256. / 255.;const float UnpackDownscale = 255. / 256.;const float ShiftRight8 = 1. / 256.;
const float Inv255 = 1. / 255.;
const vec4 PackFactors = vec4( 1.0, 256.0, 256.0 * 256.0, 256.0 * 256.0 * 256.0 );
const vec2 UnpackFactors2 = vec2( UnpackDownscale, 1.0 / PackFactors.g );
const vec3 UnpackFactors3 = vec3( UnpackDownscale / PackFactors.rg, 1.0 / PackFactors.b );
const vec4 UnpackFactors4 = vec4( UnpackDownscale / PackFactors.rgb, 1.0 / PackFactors.a );
vec4 packDepthToRGBA( const in float v ) {
	if( v <= 0.0 )
		return vec4( 0., 0., 0., 0. );
	if( v >= 1.0 )
		return vec4( 1., 1., 1., 1. );
	float vuf;
	float af = modf( v * PackFactors.a, vuf );
	float bf = modf( vuf * ShiftRight8, vuf );
	float gf = modf( vuf * ShiftRight8, vuf );
	return vec4( vuf * Inv255, gf * PackUpscale, bf * PackUpscale, af );
}
vec3 packDepthToRGB( const in float v ) {
	if( v <= 0.0 )
		return vec3( 0., 0., 0. );
	if( v >= 1.0 )
		return vec3( 1., 1., 1. );
	float vuf;
	float bf = modf( v * PackFactors.b, vuf );
	float gf = modf( vuf * ShiftRight8, vuf );
	return vec3( vuf * Inv255, gf * PackUpscale, bf );
}
vec2 packDepthToRG( const in float v ) {
	if( v <= 0.0 )
		return vec2( 0., 0. );
	if( v >= 1.0 )
		return vec2( 1., 1. );
	float vuf;
	float gf = modf( v * 256., vuf );
	return vec2( vuf * Inv255, gf );
}
float unpackRGBAToDepth( const in vec4 v ) {
	return dot( v, UnpackFactors4 );
}
float unpackRGBToDepth( const in vec3 v ) {
	return dot( v, UnpackFactors3 );
}
float unpackRGToDepth( const in vec2 v ) {
	return v.r * UnpackFactors2.r + v.g * UnpackFactors2.g;
}
vec4 pack2HalfToRGBA( const in vec2 v ) {
	vec4 r = vec4( v.x, fract( v.x * 255.0 ), v.y, fract( v.y * 255.0 ) );
	return vec4( r.x - r.y / 255.0, r.y, r.z - r.w / 255.0, r.w );
}
vec2 unpackRGBATo2Half( const in vec4 v ) {
	return vec2( v.x + ( v.y / 255.0 ), v.z + ( v.w / 255.0 ) );
}
float viewZToOrthographicDepth( const in float viewZ, const in float near, const in float far ) {
	return ( viewZ + near ) / ( near - far );
}
float orthographicDepthToViewZ( const in float depth, const in float near, const in float far ) {
	return depth * ( near - far ) - near;
}
float viewZToPerspectiveDepth( const in float viewZ, const in float near, const in float far ) {
	return ( ( near + viewZ ) * far ) / ( ( far - near ) * viewZ );
}
float perspectiveDepthToViewZ( const in float depth, const in float near, const in float far ) {
	return ( near * far ) / ( ( far - near ) * depth - far );
}`,z1=`#ifdef PREMULTIPLIED_ALPHA
	gl_FragColor.rgb *= gl_FragColor.a;
#endif`,I1=`vec4 mvPosition = vec4( transformed, 1.0 );
#ifdef USE_BATCHING
	mvPosition = batchingMatrix * mvPosition;
#endif
#ifdef USE_INSTANCING
	mvPosition = instanceMatrix * mvPosition;
#endif
mvPosition = modelViewMatrix * mvPosition;
gl_Position = projectionMatrix * mvPosition;`,B1=`#ifdef DITHERING
	gl_FragColor.rgb = dithering( gl_FragColor.rgb );
#endif`,F1=`#ifdef DITHERING
	vec3 dithering( vec3 color ) {
		float grid_position = rand( gl_FragCoord.xy );
		vec3 dither_shift_RGB = vec3( 0.25 / 255.0, -0.25 / 255.0, 0.25 / 255.0 );
		dither_shift_RGB = mix( 2.0 * dither_shift_RGB, -2.0 * dither_shift_RGB, grid_position );
		return color + dither_shift_RGB;
	}
#endif`,H1=`float roughnessFactor = roughness;
#ifdef USE_ROUGHNESSMAP
	vec4 texelRoughness = texture2D( roughnessMap, vRoughnessMapUv );
	roughnessFactor *= texelRoughness.g;
#endif`,G1=`#ifdef USE_ROUGHNESSMAP
	uniform sampler2D roughnessMap;
#endif`,V1=`#if NUM_SPOT_LIGHT_COORDS > 0
	varying vec4 vSpotLightCoord[ NUM_SPOT_LIGHT_COORDS ];
#endif
#if NUM_SPOT_LIGHT_MAPS > 0
	uniform sampler2D spotLightMap[ NUM_SPOT_LIGHT_MAPS ];
#endif
#ifdef USE_SHADOWMAP
	#if NUM_DIR_LIGHT_SHADOWS > 0
		uniform sampler2D directionalShadowMap[ NUM_DIR_LIGHT_SHADOWS ];
		varying vec4 vDirectionalShadowCoord[ NUM_DIR_LIGHT_SHADOWS ];
		struct DirectionalLightShadow {
			float shadowIntensity;
			float shadowBias;
			float shadowNormalBias;
			float shadowRadius;
			vec2 shadowMapSize;
		};
		uniform DirectionalLightShadow directionalLightShadows[ NUM_DIR_LIGHT_SHADOWS ];
	#endif
	#if NUM_SPOT_LIGHT_SHADOWS > 0
		uniform sampler2D spotShadowMap[ NUM_SPOT_LIGHT_SHADOWS ];
		struct SpotLightShadow {
			float shadowIntensity;
			float shadowBias;
			float shadowNormalBias;
			float shadowRadius;
			vec2 shadowMapSize;
		};
		uniform SpotLightShadow spotLightShadows[ NUM_SPOT_LIGHT_SHADOWS ];
	#endif
	#if NUM_POINT_LIGHT_SHADOWS > 0
		uniform sampler2D pointShadowMap[ NUM_POINT_LIGHT_SHADOWS ];
		varying vec4 vPointShadowCoord[ NUM_POINT_LIGHT_SHADOWS ];
		struct PointLightShadow {
			float shadowIntensity;
			float shadowBias;
			float shadowNormalBias;
			float shadowRadius;
			vec2 shadowMapSize;
			float shadowCameraNear;
			float shadowCameraFar;
		};
		uniform PointLightShadow pointLightShadows[ NUM_POINT_LIGHT_SHADOWS ];
	#endif
	float texture2DCompare( sampler2D depths, vec2 uv, float compare ) {
		return step( compare, unpackRGBAToDepth( texture2D( depths, uv ) ) );
	}
	vec2 texture2DDistribution( sampler2D shadow, vec2 uv ) {
		return unpackRGBATo2Half( texture2D( shadow, uv ) );
	}
	float VSMShadow (sampler2D shadow, vec2 uv, float compare ){
		float occlusion = 1.0;
		vec2 distribution = texture2DDistribution( shadow, uv );
		float hard_shadow = step( compare , distribution.x );
		if (hard_shadow != 1.0 ) {
			float distance = compare - distribution.x ;
			float variance = max( 0.00000, distribution.y * distribution.y );
			float softness_probability = variance / (variance + distance * distance );			softness_probability = clamp( ( softness_probability - 0.3 ) / ( 0.95 - 0.3 ), 0.0, 1.0 );			occlusion = clamp( max( hard_shadow, softness_probability ), 0.0, 1.0 );
		}
		return occlusion;
	}
	float getShadow( sampler2D shadowMap, vec2 shadowMapSize, float shadowIntensity, float shadowBias, float shadowRadius, vec4 shadowCoord ) {
		float shadow = 1.0;
		shadowCoord.xyz /= shadowCoord.w;
		shadowCoord.z += shadowBias;
		bool inFrustum = shadowCoord.x >= 0.0 && shadowCoord.x <= 1.0 && shadowCoord.y >= 0.0 && shadowCoord.y <= 1.0;
		bool frustumTest = inFrustum && shadowCoord.z <= 1.0;
		if ( frustumTest ) {
		#if defined( SHADOWMAP_TYPE_PCF )
			vec2 texelSize = vec2( 1.0 ) / shadowMapSize;
			float dx0 = - texelSize.x * shadowRadius;
			float dy0 = - texelSize.y * shadowRadius;
			float dx1 = + texelSize.x * shadowRadius;
			float dy1 = + texelSize.y * shadowRadius;
			float dx2 = dx0 / 2.0;
			float dy2 = dy0 / 2.0;
			float dx3 = dx1 / 2.0;
			float dy3 = dy1 / 2.0;
			shadow = (
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx0, dy0 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( 0.0, dy0 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx1, dy0 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx2, dy2 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( 0.0, dy2 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx3, dy2 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx0, 0.0 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx2, 0.0 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy, shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx3, 0.0 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx1, 0.0 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx2, dy3 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( 0.0, dy3 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx3, dy3 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx0, dy1 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( 0.0, dy1 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, shadowCoord.xy + vec2( dx1, dy1 ), shadowCoord.z )
			) * ( 1.0 / 17.0 );
		#elif defined( SHADOWMAP_TYPE_PCF_SOFT )
			vec2 texelSize = vec2( 1.0 ) / shadowMapSize;
			float dx = texelSize.x;
			float dy = texelSize.y;
			vec2 uv = shadowCoord.xy;
			vec2 f = fract( uv * shadowMapSize + 0.5 );
			uv -= f * texelSize;
			shadow = (
				texture2DCompare( shadowMap, uv, shadowCoord.z ) +
				texture2DCompare( shadowMap, uv + vec2( dx, 0.0 ), shadowCoord.z ) +
				texture2DCompare( shadowMap, uv + vec2( 0.0, dy ), shadowCoord.z ) +
				texture2DCompare( shadowMap, uv + texelSize, shadowCoord.z ) +
				mix( texture2DCompare( shadowMap, uv + vec2( -dx, 0.0 ), shadowCoord.z ),
					 texture2DCompare( shadowMap, uv + vec2( 2.0 * dx, 0.0 ), shadowCoord.z ),
					 f.x ) +
				mix( texture2DCompare( shadowMap, uv + vec2( -dx, dy ), shadowCoord.z ),
					 texture2DCompare( shadowMap, uv + vec2( 2.0 * dx, dy ), shadowCoord.z ),
					 f.x ) +
				mix( texture2DCompare( shadowMap, uv + vec2( 0.0, -dy ), shadowCoord.z ),
					 texture2DCompare( shadowMap, uv + vec2( 0.0, 2.0 * dy ), shadowCoord.z ),
					 f.y ) +
				mix( texture2DCompare( shadowMap, uv + vec2( dx, -dy ), shadowCoord.z ),
					 texture2DCompare( shadowMap, uv + vec2( dx, 2.0 * dy ), shadowCoord.z ),
					 f.y ) +
				mix( mix( texture2DCompare( shadowMap, uv + vec2( -dx, -dy ), shadowCoord.z ),
						  texture2DCompare( shadowMap, uv + vec2( 2.0 * dx, -dy ), shadowCoord.z ),
						  f.x ),
					 mix( texture2DCompare( shadowMap, uv + vec2( -dx, 2.0 * dy ), shadowCoord.z ),
						  texture2DCompare( shadowMap, uv + vec2( 2.0 * dx, 2.0 * dy ), shadowCoord.z ),
						  f.x ),
					 f.y )
			) * ( 1.0 / 9.0 );
		#elif defined( SHADOWMAP_TYPE_VSM )
			shadow = VSMShadow( shadowMap, shadowCoord.xy, shadowCoord.z );
		#else
			shadow = texture2DCompare( shadowMap, shadowCoord.xy, shadowCoord.z );
		#endif
		}
		return mix( 1.0, shadow, shadowIntensity );
	}
	vec2 cubeToUV( vec3 v, float texelSizeY ) {
		vec3 absV = abs( v );
		float scaleToCube = 1.0 / max( absV.x, max( absV.y, absV.z ) );
		absV *= scaleToCube;
		v *= scaleToCube * ( 1.0 - 2.0 * texelSizeY );
		vec2 planar = v.xy;
		float almostATexel = 1.5 * texelSizeY;
		float almostOne = 1.0 - almostATexel;
		if ( absV.z >= almostOne ) {
			if ( v.z > 0.0 )
				planar.x = 4.0 - v.x;
		} else if ( absV.x >= almostOne ) {
			float signX = sign( v.x );
			planar.x = v.z * signX + 2.0 * signX;
		} else if ( absV.y >= almostOne ) {
			float signY = sign( v.y );
			planar.x = v.x + 2.0 * signY + 2.0;
			planar.y = v.z * signY - 2.0;
		}
		return vec2( 0.125, 0.25 ) * planar + vec2( 0.375, 0.75 );
	}
	float getPointShadow( sampler2D shadowMap, vec2 shadowMapSize, float shadowIntensity, float shadowBias, float shadowRadius, vec4 shadowCoord, float shadowCameraNear, float shadowCameraFar ) {
		float shadow = 1.0;
		vec3 lightToPosition = shadowCoord.xyz;
		
		float lightToPositionLength = length( lightToPosition );
		if ( lightToPositionLength - shadowCameraFar <= 0.0 && lightToPositionLength - shadowCameraNear >= 0.0 ) {
			float dp = ( lightToPositionLength - shadowCameraNear ) / ( shadowCameraFar - shadowCameraNear );			dp += shadowBias;
			vec3 bd3D = normalize( lightToPosition );
			vec2 texelSize = vec2( 1.0 ) / ( shadowMapSize * vec2( 4.0, 2.0 ) );
			#if defined( SHADOWMAP_TYPE_PCF ) || defined( SHADOWMAP_TYPE_PCF_SOFT ) || defined( SHADOWMAP_TYPE_VSM )
				vec2 offset = vec2( - 1, 1 ) * shadowRadius * texelSize.y;
				shadow = (
					texture2DCompare( shadowMap, cubeToUV( bd3D + offset.xyy, texelSize.y ), dp ) +
					texture2DCompare( shadowMap, cubeToUV( bd3D + offset.yyy, texelSize.y ), dp ) +
					texture2DCompare( shadowMap, cubeToUV( bd3D + offset.xyx, texelSize.y ), dp ) +
					texture2DCompare( shadowMap, cubeToUV( bd3D + offset.yyx, texelSize.y ), dp ) +
					texture2DCompare( shadowMap, cubeToUV( bd3D, texelSize.y ), dp ) +
					texture2DCompare( shadowMap, cubeToUV( bd3D + offset.xxy, texelSize.y ), dp ) +
					texture2DCompare( shadowMap, cubeToUV( bd3D + offset.yxy, texelSize.y ), dp ) +
					texture2DCompare( shadowMap, cubeToUV( bd3D + offset.xxx, texelSize.y ), dp ) +
					texture2DCompare( shadowMap, cubeToUV( bd3D + offset.yxx, texelSize.y ), dp )
				) * ( 1.0 / 9.0 );
			#else
				shadow = texture2DCompare( shadowMap, cubeToUV( bd3D, texelSize.y ), dp );
			#endif
		}
		return mix( 1.0, shadow, shadowIntensity );
	}
#endif`,k1=`#if NUM_SPOT_LIGHT_COORDS > 0
	uniform mat4 spotLightMatrix[ NUM_SPOT_LIGHT_COORDS ];
	varying vec4 vSpotLightCoord[ NUM_SPOT_LIGHT_COORDS ];
#endif
#ifdef USE_SHADOWMAP
	#if NUM_DIR_LIGHT_SHADOWS > 0
		uniform mat4 directionalShadowMatrix[ NUM_DIR_LIGHT_SHADOWS ];
		varying vec4 vDirectionalShadowCoord[ NUM_DIR_LIGHT_SHADOWS ];
		struct DirectionalLightShadow {
			float shadowIntensity;
			float shadowBias;
			float shadowNormalBias;
			float shadowRadius;
			vec2 shadowMapSize;
		};
		uniform DirectionalLightShadow directionalLightShadows[ NUM_DIR_LIGHT_SHADOWS ];
	#endif
	#if NUM_SPOT_LIGHT_SHADOWS > 0
		struct SpotLightShadow {
			float shadowIntensity;
			float shadowBias;
			float shadowNormalBias;
			float shadowRadius;
			vec2 shadowMapSize;
		};
		uniform SpotLightShadow spotLightShadows[ NUM_SPOT_LIGHT_SHADOWS ];
	#endif
	#if NUM_POINT_LIGHT_SHADOWS > 0
		uniform mat4 pointShadowMatrix[ NUM_POINT_LIGHT_SHADOWS ];
		varying vec4 vPointShadowCoord[ NUM_POINT_LIGHT_SHADOWS ];
		struct PointLightShadow {
			float shadowIntensity;
			float shadowBias;
			float shadowNormalBias;
			float shadowRadius;
			vec2 shadowMapSize;
			float shadowCameraNear;
			float shadowCameraFar;
		};
		uniform PointLightShadow pointLightShadows[ NUM_POINT_LIGHT_SHADOWS ];
	#endif
#endif`,X1=`#if ( defined( USE_SHADOWMAP ) && ( NUM_DIR_LIGHT_SHADOWS > 0 || NUM_POINT_LIGHT_SHADOWS > 0 ) ) || ( NUM_SPOT_LIGHT_COORDS > 0 )
	vec3 shadowWorldNormal = inverseTransformDirection( transformedNormal, viewMatrix );
	vec4 shadowWorldPosition;
#endif
#if defined( USE_SHADOWMAP )
	#if NUM_DIR_LIGHT_SHADOWS > 0
		#pragma unroll_loop_start
		for ( int i = 0; i < NUM_DIR_LIGHT_SHADOWS; i ++ ) {
			shadowWorldPosition = worldPosition + vec4( shadowWorldNormal * directionalLightShadows[ i ].shadowNormalBias, 0 );
			vDirectionalShadowCoord[ i ] = directionalShadowMatrix[ i ] * shadowWorldPosition;
		}
		#pragma unroll_loop_end
	#endif
	#if NUM_POINT_LIGHT_SHADOWS > 0
		#pragma unroll_loop_start
		for ( int i = 0; i < NUM_POINT_LIGHT_SHADOWS; i ++ ) {
			shadowWorldPosition = worldPosition + vec4( shadowWorldNormal * pointLightShadows[ i ].shadowNormalBias, 0 );
			vPointShadowCoord[ i ] = pointShadowMatrix[ i ] * shadowWorldPosition;
		}
		#pragma unroll_loop_end
	#endif
#endif
#if NUM_SPOT_LIGHT_COORDS > 0
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_SPOT_LIGHT_COORDS; i ++ ) {
		shadowWorldPosition = worldPosition;
		#if ( defined( USE_SHADOWMAP ) && UNROLLED_LOOP_INDEX < NUM_SPOT_LIGHT_SHADOWS )
			shadowWorldPosition.xyz += shadowWorldNormal * spotLightShadows[ i ].shadowNormalBias;
		#endif
		vSpotLightCoord[ i ] = spotLightMatrix[ i ] * shadowWorldPosition;
	}
	#pragma unroll_loop_end
#endif`,q1=`float getShadowMask() {
	float shadow = 1.0;
	#ifdef USE_SHADOWMAP
	#if NUM_DIR_LIGHT_SHADOWS > 0
	DirectionalLightShadow directionalLight;
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_DIR_LIGHT_SHADOWS; i ++ ) {
		directionalLight = directionalLightShadows[ i ];
		shadow *= receiveShadow ? getShadow( directionalShadowMap[ i ], directionalLight.shadowMapSize, directionalLight.shadowIntensity, directionalLight.shadowBias, directionalLight.shadowRadius, vDirectionalShadowCoord[ i ] ) : 1.0;
	}
	#pragma unroll_loop_end
	#endif
	#if NUM_SPOT_LIGHT_SHADOWS > 0
	SpotLightShadow spotLight;
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_SPOT_LIGHT_SHADOWS; i ++ ) {
		spotLight = spotLightShadows[ i ];
		shadow *= receiveShadow ? getShadow( spotShadowMap[ i ], spotLight.shadowMapSize, spotLight.shadowIntensity, spotLight.shadowBias, spotLight.shadowRadius, vSpotLightCoord[ i ] ) : 1.0;
	}
	#pragma unroll_loop_end
	#endif
	#if NUM_POINT_LIGHT_SHADOWS > 0
	PointLightShadow pointLight;
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_POINT_LIGHT_SHADOWS; i ++ ) {
		pointLight = pointLightShadows[ i ];
		shadow *= receiveShadow ? getPointShadow( pointShadowMap[ i ], pointLight.shadowMapSize, pointLight.shadowIntensity, pointLight.shadowBias, pointLight.shadowRadius, vPointShadowCoord[ i ], pointLight.shadowCameraNear, pointLight.shadowCameraFar ) : 1.0;
	}
	#pragma unroll_loop_end
	#endif
	#endif
	return shadow;
}`,Y1=`#ifdef USE_SKINNING
	mat4 boneMatX = getBoneMatrix( skinIndex.x );
	mat4 boneMatY = getBoneMatrix( skinIndex.y );
	mat4 boneMatZ = getBoneMatrix( skinIndex.z );
	mat4 boneMatW = getBoneMatrix( skinIndex.w );
#endif`,W1=`#ifdef USE_SKINNING
	uniform mat4 bindMatrix;
	uniform mat4 bindMatrixInverse;
	uniform highp sampler2D boneTexture;
	mat4 getBoneMatrix( const in float i ) {
		int size = textureSize( boneTexture, 0 ).x;
		int j = int( i ) * 4;
		int x = j % size;
		int y = j / size;
		vec4 v1 = texelFetch( boneTexture, ivec2( x, y ), 0 );
		vec4 v2 = texelFetch( boneTexture, ivec2( x + 1, y ), 0 );
		vec4 v3 = texelFetch( boneTexture, ivec2( x + 2, y ), 0 );
		vec4 v4 = texelFetch( boneTexture, ivec2( x + 3, y ), 0 );
		return mat4( v1, v2, v3, v4 );
	}
#endif`,j1=`#ifdef USE_SKINNING
	vec4 skinVertex = bindMatrix * vec4( transformed, 1.0 );
	vec4 skinned = vec4( 0.0 );
	skinned += boneMatX * skinVertex * skinWeight.x;
	skinned += boneMatY * skinVertex * skinWeight.y;
	skinned += boneMatZ * skinVertex * skinWeight.z;
	skinned += boneMatW * skinVertex * skinWeight.w;
	transformed = ( bindMatrixInverse * skinned ).xyz;
#endif`,Z1=`#ifdef USE_SKINNING
	mat4 skinMatrix = mat4( 0.0 );
	skinMatrix += skinWeight.x * boneMatX;
	skinMatrix += skinWeight.y * boneMatY;
	skinMatrix += skinWeight.z * boneMatZ;
	skinMatrix += skinWeight.w * boneMatW;
	skinMatrix = bindMatrixInverse * skinMatrix * bindMatrix;
	objectNormal = vec4( skinMatrix * vec4( objectNormal, 0.0 ) ).xyz;
	#ifdef USE_TANGENT
		objectTangent = vec4( skinMatrix * vec4( objectTangent, 0.0 ) ).xyz;
	#endif
#endif`,K1=`float specularStrength;
#ifdef USE_SPECULARMAP
	vec4 texelSpecular = texture2D( specularMap, vSpecularMapUv );
	specularStrength = texelSpecular.r;
#else
	specularStrength = 1.0;
#endif`,Q1=`#ifdef USE_SPECULARMAP
	uniform sampler2D specularMap;
#endif`,J1=`#if defined( TONE_MAPPING )
	gl_FragColor.rgb = toneMapping( gl_FragColor.rgb );
#endif`,$1=`#ifndef saturate
#define saturate( a ) clamp( a, 0.0, 1.0 )
#endif
uniform float toneMappingExposure;
vec3 LinearToneMapping( vec3 color ) {
	return saturate( toneMappingExposure * color );
}
vec3 ReinhardToneMapping( vec3 color ) {
	color *= toneMappingExposure;
	return saturate( color / ( vec3( 1.0 ) + color ) );
}
vec3 CineonToneMapping( vec3 color ) {
	color *= toneMappingExposure;
	color = max( vec3( 0.0 ), color - 0.004 );
	return pow( ( color * ( 6.2 * color + 0.5 ) ) / ( color * ( 6.2 * color + 1.7 ) + 0.06 ), vec3( 2.2 ) );
}
vec3 RRTAndODTFit( vec3 v ) {
	vec3 a = v * ( v + 0.0245786 ) - 0.000090537;
	vec3 b = v * ( 0.983729 * v + 0.4329510 ) + 0.238081;
	return a / b;
}
vec3 ACESFilmicToneMapping( vec3 color ) {
	const mat3 ACESInputMat = mat3(
		vec3( 0.59719, 0.07600, 0.02840 ),		vec3( 0.35458, 0.90834, 0.13383 ),
		vec3( 0.04823, 0.01566, 0.83777 )
	);
	const mat3 ACESOutputMat = mat3(
		vec3(  1.60475, -0.10208, -0.00327 ),		vec3( -0.53108,  1.10813, -0.07276 ),
		vec3( -0.07367, -0.00605,  1.07602 )
	);
	color *= toneMappingExposure / 0.6;
	color = ACESInputMat * color;
	color = RRTAndODTFit( color );
	color = ACESOutputMat * color;
	return saturate( color );
}
const mat3 LINEAR_REC2020_TO_LINEAR_SRGB = mat3(
	vec3( 1.6605, - 0.1246, - 0.0182 ),
	vec3( - 0.5876, 1.1329, - 0.1006 ),
	vec3( - 0.0728, - 0.0083, 1.1187 )
);
const mat3 LINEAR_SRGB_TO_LINEAR_REC2020 = mat3(
	vec3( 0.6274, 0.0691, 0.0164 ),
	vec3( 0.3293, 0.9195, 0.0880 ),
	vec3( 0.0433, 0.0113, 0.8956 )
);
vec3 agxDefaultContrastApprox( vec3 x ) {
	vec3 x2 = x * x;
	vec3 x4 = x2 * x2;
	return + 15.5 * x4 * x2
		- 40.14 * x4 * x
		+ 31.96 * x4
		- 6.868 * x2 * x
		+ 0.4298 * x2
		+ 0.1191 * x
		- 0.00232;
}
vec3 AgXToneMapping( vec3 color ) {
	const mat3 AgXInsetMatrix = mat3(
		vec3( 0.856627153315983, 0.137318972929847, 0.11189821299995 ),
		vec3( 0.0951212405381588, 0.761241990602591, 0.0767994186031903 ),
		vec3( 0.0482516061458583, 0.101439036467562, 0.811302368396859 )
	);
	const mat3 AgXOutsetMatrix = mat3(
		vec3( 1.1271005818144368, - 0.1413297634984383, - 0.14132976349843826 ),
		vec3( - 0.11060664309660323, 1.157823702216272, - 0.11060664309660294 ),
		vec3( - 0.016493938717834573, - 0.016493938717834257, 1.2519364065950405 )
	);
	const float AgxMinEv = - 12.47393;	const float AgxMaxEv = 4.026069;
	color *= toneMappingExposure;
	color = LINEAR_SRGB_TO_LINEAR_REC2020 * color;
	color = AgXInsetMatrix * color;
	color = max( color, 1e-10 );	color = log2( color );
	color = ( color - AgxMinEv ) / ( AgxMaxEv - AgxMinEv );
	color = clamp( color, 0.0, 1.0 );
	color = agxDefaultContrastApprox( color );
	color = AgXOutsetMatrix * color;
	color = pow( max( vec3( 0.0 ), color ), vec3( 2.2 ) );
	color = LINEAR_REC2020_TO_LINEAR_SRGB * color;
	color = clamp( color, 0.0, 1.0 );
	return color;
}
vec3 NeutralToneMapping( vec3 color ) {
	const float StartCompression = 0.8 - 0.04;
	const float Desaturation = 0.15;
	color *= toneMappingExposure;
	float x = min( color.r, min( color.g, color.b ) );
	float offset = x < 0.08 ? x - 6.25 * x * x : 0.04;
	color -= offset;
	float peak = max( color.r, max( color.g, color.b ) );
	if ( peak < StartCompression ) return color;
	float d = 1. - StartCompression;
	float newPeak = 1. - d * d / ( peak + d - StartCompression );
	color *= newPeak / peak;
	float g = 1. - 1. / ( Desaturation * ( peak - newPeak ) + 1. );
	return mix( color, vec3( newPeak ), g );
}
vec3 CustomToneMapping( vec3 color ) { return color; }`,tA=`#ifdef USE_TRANSMISSION
	material.transmission = transmission;
	material.transmissionAlpha = 1.0;
	material.thickness = thickness;
	material.attenuationDistance = attenuationDistance;
	material.attenuationColor = attenuationColor;
	#ifdef USE_TRANSMISSIONMAP
		material.transmission *= texture2D( transmissionMap, vTransmissionMapUv ).r;
	#endif
	#ifdef USE_THICKNESSMAP
		material.thickness *= texture2D( thicknessMap, vThicknessMapUv ).g;
	#endif
	vec3 pos = vWorldPosition;
	vec3 v = normalize( cameraPosition - pos );
	vec3 n = inverseTransformDirection( normal, viewMatrix );
	vec4 transmitted = getIBLVolumeRefraction(
		n, v, material.roughness, material.diffuseColor, material.specularColor, material.specularF90,
		pos, modelMatrix, viewMatrix, projectionMatrix, material.dispersion, material.ior, material.thickness,
		material.attenuationColor, material.attenuationDistance );
	material.transmissionAlpha = mix( material.transmissionAlpha, transmitted.a, material.transmission );
	totalDiffuse = mix( totalDiffuse, transmitted.rgb, material.transmission );
#endif`,eA=`#ifdef USE_TRANSMISSION
	uniform float transmission;
	uniform float thickness;
	uniform float attenuationDistance;
	uniform vec3 attenuationColor;
	#ifdef USE_TRANSMISSIONMAP
		uniform sampler2D transmissionMap;
	#endif
	#ifdef USE_THICKNESSMAP
		uniform sampler2D thicknessMap;
	#endif
	uniform vec2 transmissionSamplerSize;
	uniform sampler2D transmissionSamplerMap;
	uniform mat4 modelMatrix;
	uniform mat4 projectionMatrix;
	varying vec3 vWorldPosition;
	float w0( float a ) {
		return ( 1.0 / 6.0 ) * ( a * ( a * ( - a + 3.0 ) - 3.0 ) + 1.0 );
	}
	float w1( float a ) {
		return ( 1.0 / 6.0 ) * ( a *  a * ( 3.0 * a - 6.0 ) + 4.0 );
	}
	float w2( float a ){
		return ( 1.0 / 6.0 ) * ( a * ( a * ( - 3.0 * a + 3.0 ) + 3.0 ) + 1.0 );
	}
	float w3( float a ) {
		return ( 1.0 / 6.0 ) * ( a * a * a );
	}
	float g0( float a ) {
		return w0( a ) + w1( a );
	}
	float g1( float a ) {
		return w2( a ) + w3( a );
	}
	float h0( float a ) {
		return - 1.0 + w1( a ) / ( w0( a ) + w1( a ) );
	}
	float h1( float a ) {
		return 1.0 + w3( a ) / ( w2( a ) + w3( a ) );
	}
	vec4 bicubic( sampler2D tex, vec2 uv, vec4 texelSize, float lod ) {
		uv = uv * texelSize.zw + 0.5;
		vec2 iuv = floor( uv );
		vec2 fuv = fract( uv );
		float g0x = g0( fuv.x );
		float g1x = g1( fuv.x );
		float h0x = h0( fuv.x );
		float h1x = h1( fuv.x );
		float h0y = h0( fuv.y );
		float h1y = h1( fuv.y );
		vec2 p0 = ( vec2( iuv.x + h0x, iuv.y + h0y ) - 0.5 ) * texelSize.xy;
		vec2 p1 = ( vec2( iuv.x + h1x, iuv.y + h0y ) - 0.5 ) * texelSize.xy;
		vec2 p2 = ( vec2( iuv.x + h0x, iuv.y + h1y ) - 0.5 ) * texelSize.xy;
		vec2 p3 = ( vec2( iuv.x + h1x, iuv.y + h1y ) - 0.5 ) * texelSize.xy;
		return g0( fuv.y ) * ( g0x * textureLod( tex, p0, lod ) + g1x * textureLod( tex, p1, lod ) ) +
			g1( fuv.y ) * ( g0x * textureLod( tex, p2, lod ) + g1x * textureLod( tex, p3, lod ) );
	}
	vec4 textureBicubic( sampler2D sampler, vec2 uv, float lod ) {
		vec2 fLodSize = vec2( textureSize( sampler, int( lod ) ) );
		vec2 cLodSize = vec2( textureSize( sampler, int( lod + 1.0 ) ) );
		vec2 fLodSizeInv = 1.0 / fLodSize;
		vec2 cLodSizeInv = 1.0 / cLodSize;
		vec4 fSample = bicubic( sampler, uv, vec4( fLodSizeInv, fLodSize ), floor( lod ) );
		vec4 cSample = bicubic( sampler, uv, vec4( cLodSizeInv, cLodSize ), ceil( lod ) );
		return mix( fSample, cSample, fract( lod ) );
	}
	vec3 getVolumeTransmissionRay( const in vec3 n, const in vec3 v, const in float thickness, const in float ior, const in mat4 modelMatrix ) {
		vec3 refractionVector = refract( - v, normalize( n ), 1.0 / ior );
		vec3 modelScale;
		modelScale.x = length( vec3( modelMatrix[ 0 ].xyz ) );
		modelScale.y = length( vec3( modelMatrix[ 1 ].xyz ) );
		modelScale.z = length( vec3( modelMatrix[ 2 ].xyz ) );
		return normalize( refractionVector ) * thickness * modelScale;
	}
	float applyIorToRoughness( const in float roughness, const in float ior ) {
		return roughness * clamp( ior * 2.0 - 2.0, 0.0, 1.0 );
	}
	vec4 getTransmissionSample( const in vec2 fragCoord, const in float roughness, const in float ior ) {
		float lod = log2( transmissionSamplerSize.x ) * applyIorToRoughness( roughness, ior );
		return textureBicubic( transmissionSamplerMap, fragCoord.xy, lod );
	}
	vec3 volumeAttenuation( const in float transmissionDistance, const in vec3 attenuationColor, const in float attenuationDistance ) {
		if ( isinf( attenuationDistance ) ) {
			return vec3( 1.0 );
		} else {
			vec3 attenuationCoefficient = -log( attenuationColor ) / attenuationDistance;
			vec3 transmittance = exp( - attenuationCoefficient * transmissionDistance );			return transmittance;
		}
	}
	vec4 getIBLVolumeRefraction( const in vec3 n, const in vec3 v, const in float roughness, const in vec3 diffuseColor,
		const in vec3 specularColor, const in float specularF90, const in vec3 position, const in mat4 modelMatrix,
		const in mat4 viewMatrix, const in mat4 projMatrix, const in float dispersion, const in float ior, const in float thickness,
		const in vec3 attenuationColor, const in float attenuationDistance ) {
		vec4 transmittedLight;
		vec3 transmittance;
		#ifdef USE_DISPERSION
			float halfSpread = ( ior - 1.0 ) * 0.025 * dispersion;
			vec3 iors = vec3( ior - halfSpread, ior, ior + halfSpread );
			for ( int i = 0; i < 3; i ++ ) {
				vec3 transmissionRay = getVolumeTransmissionRay( n, v, thickness, iors[ i ], modelMatrix );
				vec3 refractedRayExit = position + transmissionRay;
		
				vec4 ndcPos = projMatrix * viewMatrix * vec4( refractedRayExit, 1.0 );
				vec2 refractionCoords = ndcPos.xy / ndcPos.w;
				refractionCoords += 1.0;
				refractionCoords /= 2.0;
		
				vec4 transmissionSample = getTransmissionSample( refractionCoords, roughness, iors[ i ] );
				transmittedLight[ i ] = transmissionSample[ i ];
				transmittedLight.a += transmissionSample.a;
				transmittance[ i ] = diffuseColor[ i ] * volumeAttenuation( length( transmissionRay ), attenuationColor, attenuationDistance )[ i ];
			}
			transmittedLight.a /= 3.0;
		
		#else
		
			vec3 transmissionRay = getVolumeTransmissionRay( n, v, thickness, ior, modelMatrix );
			vec3 refractedRayExit = position + transmissionRay;
			vec4 ndcPos = projMatrix * viewMatrix * vec4( refractedRayExit, 1.0 );
			vec2 refractionCoords = ndcPos.xy / ndcPos.w;
			refractionCoords += 1.0;
			refractionCoords /= 2.0;
			transmittedLight = getTransmissionSample( refractionCoords, roughness, ior );
			transmittance = diffuseColor * volumeAttenuation( length( transmissionRay ), attenuationColor, attenuationDistance );
		
		#endif
		vec3 attenuatedColor = transmittance * transmittedLight.rgb;
		vec3 F = EnvironmentBRDF( n, v, specularColor, specularF90, roughness );
		float transmittanceFactor = ( transmittance.r + transmittance.g + transmittance.b ) / 3.0;
		return vec4( ( 1.0 - F ) * attenuatedColor, 1.0 - ( 1.0 - transmittedLight.a ) * transmittanceFactor );
	}
#endif`,nA=`#if defined( USE_UV ) || defined( USE_ANISOTROPY )
	varying vec2 vUv;
#endif
#ifdef USE_MAP
	varying vec2 vMapUv;
#endif
#ifdef USE_ALPHAMAP
	varying vec2 vAlphaMapUv;
#endif
#ifdef USE_LIGHTMAP
	varying vec2 vLightMapUv;
#endif
#ifdef USE_AOMAP
	varying vec2 vAoMapUv;
#endif
#ifdef USE_BUMPMAP
	varying vec2 vBumpMapUv;
#endif
#ifdef USE_NORMALMAP
	varying vec2 vNormalMapUv;
#endif
#ifdef USE_EMISSIVEMAP
	varying vec2 vEmissiveMapUv;
#endif
#ifdef USE_METALNESSMAP
	varying vec2 vMetalnessMapUv;
#endif
#ifdef USE_ROUGHNESSMAP
	varying vec2 vRoughnessMapUv;
#endif
#ifdef USE_ANISOTROPYMAP
	varying vec2 vAnisotropyMapUv;
#endif
#ifdef USE_CLEARCOATMAP
	varying vec2 vClearcoatMapUv;
#endif
#ifdef USE_CLEARCOAT_NORMALMAP
	varying vec2 vClearcoatNormalMapUv;
#endif
#ifdef USE_CLEARCOAT_ROUGHNESSMAP
	varying vec2 vClearcoatRoughnessMapUv;
#endif
#ifdef USE_IRIDESCENCEMAP
	varying vec2 vIridescenceMapUv;
#endif
#ifdef USE_IRIDESCENCE_THICKNESSMAP
	varying vec2 vIridescenceThicknessMapUv;
#endif
#ifdef USE_SHEEN_COLORMAP
	varying vec2 vSheenColorMapUv;
#endif
#ifdef USE_SHEEN_ROUGHNESSMAP
	varying vec2 vSheenRoughnessMapUv;
#endif
#ifdef USE_SPECULARMAP
	varying vec2 vSpecularMapUv;
#endif
#ifdef USE_SPECULAR_COLORMAP
	varying vec2 vSpecularColorMapUv;
#endif
#ifdef USE_SPECULAR_INTENSITYMAP
	varying vec2 vSpecularIntensityMapUv;
#endif
#ifdef USE_TRANSMISSIONMAP
	uniform mat3 transmissionMapTransform;
	varying vec2 vTransmissionMapUv;
#endif
#ifdef USE_THICKNESSMAP
	uniform mat3 thicknessMapTransform;
	varying vec2 vThicknessMapUv;
#endif`,iA=`#if defined( USE_UV ) || defined( USE_ANISOTROPY )
	varying vec2 vUv;
#endif
#ifdef USE_MAP
	uniform mat3 mapTransform;
	varying vec2 vMapUv;
#endif
#ifdef USE_ALPHAMAP
	uniform mat3 alphaMapTransform;
	varying vec2 vAlphaMapUv;
#endif
#ifdef USE_LIGHTMAP
	uniform mat3 lightMapTransform;
	varying vec2 vLightMapUv;
#endif
#ifdef USE_AOMAP
	uniform mat3 aoMapTransform;
	varying vec2 vAoMapUv;
#endif
#ifdef USE_BUMPMAP
	uniform mat3 bumpMapTransform;
	varying vec2 vBumpMapUv;
#endif
#ifdef USE_NORMALMAP
	uniform mat3 normalMapTransform;
	varying vec2 vNormalMapUv;
#endif
#ifdef USE_DISPLACEMENTMAP
	uniform mat3 displacementMapTransform;
	varying vec2 vDisplacementMapUv;
#endif
#ifdef USE_EMISSIVEMAP
	uniform mat3 emissiveMapTransform;
	varying vec2 vEmissiveMapUv;
#endif
#ifdef USE_METALNESSMAP
	uniform mat3 metalnessMapTransform;
	varying vec2 vMetalnessMapUv;
#endif
#ifdef USE_ROUGHNESSMAP
	uniform mat3 roughnessMapTransform;
	varying vec2 vRoughnessMapUv;
#endif
#ifdef USE_ANISOTROPYMAP
	uniform mat3 anisotropyMapTransform;
	varying vec2 vAnisotropyMapUv;
#endif
#ifdef USE_CLEARCOATMAP
	uniform mat3 clearcoatMapTransform;
	varying vec2 vClearcoatMapUv;
#endif
#ifdef USE_CLEARCOAT_NORMALMAP
	uniform mat3 clearcoatNormalMapTransform;
	varying vec2 vClearcoatNormalMapUv;
#endif
#ifdef USE_CLEARCOAT_ROUGHNESSMAP
	uniform mat3 clearcoatRoughnessMapTransform;
	varying vec2 vClearcoatRoughnessMapUv;
#endif
#ifdef USE_SHEEN_COLORMAP
	uniform mat3 sheenColorMapTransform;
	varying vec2 vSheenColorMapUv;
#endif
#ifdef USE_SHEEN_ROUGHNESSMAP
	uniform mat3 sheenRoughnessMapTransform;
	varying vec2 vSheenRoughnessMapUv;
#endif
#ifdef USE_IRIDESCENCEMAP
	uniform mat3 iridescenceMapTransform;
	varying vec2 vIridescenceMapUv;
#endif
#ifdef USE_IRIDESCENCE_THICKNESSMAP
	uniform mat3 iridescenceThicknessMapTransform;
	varying vec2 vIridescenceThicknessMapUv;
#endif
#ifdef USE_SPECULARMAP
	uniform mat3 specularMapTransform;
	varying vec2 vSpecularMapUv;
#endif
#ifdef USE_SPECULAR_COLORMAP
	uniform mat3 specularColorMapTransform;
	varying vec2 vSpecularColorMapUv;
#endif
#ifdef USE_SPECULAR_INTENSITYMAP
	uniform mat3 specularIntensityMapTransform;
	varying vec2 vSpecularIntensityMapUv;
#endif
#ifdef USE_TRANSMISSIONMAP
	uniform mat3 transmissionMapTransform;
	varying vec2 vTransmissionMapUv;
#endif
#ifdef USE_THICKNESSMAP
	uniform mat3 thicknessMapTransform;
	varying vec2 vThicknessMapUv;
#endif`,aA=`#if defined( USE_UV ) || defined( USE_ANISOTROPY )
	vUv = vec3( uv, 1 ).xy;
#endif
#ifdef USE_MAP
	vMapUv = ( mapTransform * vec3( MAP_UV, 1 ) ).xy;
#endif
#ifdef USE_ALPHAMAP
	vAlphaMapUv = ( alphaMapTransform * vec3( ALPHAMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_LIGHTMAP
	vLightMapUv = ( lightMapTransform * vec3( LIGHTMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_AOMAP
	vAoMapUv = ( aoMapTransform * vec3( AOMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_BUMPMAP
	vBumpMapUv = ( bumpMapTransform * vec3( BUMPMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_NORMALMAP
	vNormalMapUv = ( normalMapTransform * vec3( NORMALMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_DISPLACEMENTMAP
	vDisplacementMapUv = ( displacementMapTransform * vec3( DISPLACEMENTMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_EMISSIVEMAP
	vEmissiveMapUv = ( emissiveMapTransform * vec3( EMISSIVEMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_METALNESSMAP
	vMetalnessMapUv = ( metalnessMapTransform * vec3( METALNESSMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_ROUGHNESSMAP
	vRoughnessMapUv = ( roughnessMapTransform * vec3( ROUGHNESSMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_ANISOTROPYMAP
	vAnisotropyMapUv = ( anisotropyMapTransform * vec3( ANISOTROPYMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_CLEARCOATMAP
	vClearcoatMapUv = ( clearcoatMapTransform * vec3( CLEARCOATMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_CLEARCOAT_NORMALMAP
	vClearcoatNormalMapUv = ( clearcoatNormalMapTransform * vec3( CLEARCOAT_NORMALMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_CLEARCOAT_ROUGHNESSMAP
	vClearcoatRoughnessMapUv = ( clearcoatRoughnessMapTransform * vec3( CLEARCOAT_ROUGHNESSMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_IRIDESCENCEMAP
	vIridescenceMapUv = ( iridescenceMapTransform * vec3( IRIDESCENCEMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_IRIDESCENCE_THICKNESSMAP
	vIridescenceThicknessMapUv = ( iridescenceThicknessMapTransform * vec3( IRIDESCENCE_THICKNESSMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_SHEEN_COLORMAP
	vSheenColorMapUv = ( sheenColorMapTransform * vec3( SHEEN_COLORMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_SHEEN_ROUGHNESSMAP
	vSheenRoughnessMapUv = ( sheenRoughnessMapTransform * vec3( SHEEN_ROUGHNESSMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_SPECULARMAP
	vSpecularMapUv = ( specularMapTransform * vec3( SPECULARMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_SPECULAR_COLORMAP
	vSpecularColorMapUv = ( specularColorMapTransform * vec3( SPECULAR_COLORMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_SPECULAR_INTENSITYMAP
	vSpecularIntensityMapUv = ( specularIntensityMapTransform * vec3( SPECULAR_INTENSITYMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_TRANSMISSIONMAP
	vTransmissionMapUv = ( transmissionMapTransform * vec3( TRANSMISSIONMAP_UV, 1 ) ).xy;
#endif
#ifdef USE_THICKNESSMAP
	vThicknessMapUv = ( thicknessMapTransform * vec3( THICKNESSMAP_UV, 1 ) ).xy;
#endif`,rA=`#if defined( USE_ENVMAP ) || defined( DISTANCE ) || defined ( USE_SHADOWMAP ) || defined ( USE_TRANSMISSION ) || NUM_SPOT_LIGHT_COORDS > 0
	vec4 worldPosition = vec4( transformed, 1.0 );
	#ifdef USE_BATCHING
		worldPosition = batchingMatrix * worldPosition;
	#endif
	#ifdef USE_INSTANCING
		worldPosition = instanceMatrix * worldPosition;
	#endif
	worldPosition = modelMatrix * worldPosition;
#endif`;const sA=`varying vec2 vUv;
uniform mat3 uvTransform;
void main() {
	vUv = ( uvTransform * vec3( uv, 1 ) ).xy;
	gl_Position = vec4( position.xy, 1.0, 1.0 );
}`,oA=`uniform sampler2D t2D;
uniform float backgroundIntensity;
varying vec2 vUv;
void main() {
	vec4 texColor = texture2D( t2D, vUv );
	#ifdef DECODE_VIDEO_TEXTURE
		texColor = vec4( mix( pow( texColor.rgb * 0.9478672986 + vec3( 0.0521327014 ), vec3( 2.4 ) ), texColor.rgb * 0.0773993808, vec3( lessThanEqual( texColor.rgb, vec3( 0.04045 ) ) ) ), texColor.w );
	#endif
	texColor.rgb *= backgroundIntensity;
	gl_FragColor = texColor;
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
}`,lA=`varying vec3 vWorldDirection;
#include <common>
void main() {
	vWorldDirection = transformDirection( position, modelMatrix );
	#include <begin_vertex>
	#include <project_vertex>
	gl_Position.z = gl_Position.w;
}`,cA=`#ifdef ENVMAP_TYPE_CUBE
	uniform samplerCube envMap;
#elif defined( ENVMAP_TYPE_CUBE_UV )
	uniform sampler2D envMap;
#endif
uniform float flipEnvMap;
uniform float backgroundBlurriness;
uniform float backgroundIntensity;
uniform mat3 backgroundRotation;
varying vec3 vWorldDirection;
#include <cube_uv_reflection_fragment>
void main() {
	#ifdef ENVMAP_TYPE_CUBE
		vec4 texColor = textureCube( envMap, backgroundRotation * vec3( flipEnvMap * vWorldDirection.x, vWorldDirection.yz ) );
	#elif defined( ENVMAP_TYPE_CUBE_UV )
		vec4 texColor = textureCubeUV( envMap, backgroundRotation * vWorldDirection, backgroundBlurriness );
	#else
		vec4 texColor = vec4( 0.0, 0.0, 0.0, 1.0 );
	#endif
	texColor.rgb *= backgroundIntensity;
	gl_FragColor = texColor;
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
}`,uA=`varying vec3 vWorldDirection;
#include <common>
void main() {
	vWorldDirection = transformDirection( position, modelMatrix );
	#include <begin_vertex>
	#include <project_vertex>
	gl_Position.z = gl_Position.w;
}`,fA=`uniform samplerCube tCube;
uniform float tFlip;
uniform float opacity;
varying vec3 vWorldDirection;
void main() {
	vec4 texColor = textureCube( tCube, vec3( tFlip * vWorldDirection.x, vWorldDirection.yz ) );
	gl_FragColor = texColor;
	gl_FragColor.a *= opacity;
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
}`,hA=`#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <displacementmap_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
varying vec2 vHighPrecisionZW;
void main() {
	#include <uv_vertex>
	#include <batching_vertex>
	#include <skinbase_vertex>
	#include <morphinstance_vertex>
	#ifdef USE_DISPLACEMENTMAP
		#include <beginnormal_vertex>
		#include <morphnormal_vertex>
		#include <skinnormal_vertex>
	#endif
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <displacementmap_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	vHighPrecisionZW = gl_Position.zw;
}`,dA=`#if DEPTH_PACKING == 3200
	uniform float opacity;
#endif
#include <common>
#include <packing>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
varying vec2 vHighPrecisionZW;
void main() {
	vec4 diffuseColor = vec4( 1.0 );
	#include <clipping_planes_fragment>
	#if DEPTH_PACKING == 3200
		diffuseColor.a = opacity;
	#endif
	#include <map_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	#include <logdepthbuf_fragment>
	float fragCoordZ = 0.5 * vHighPrecisionZW[0] / vHighPrecisionZW[1] + 0.5;
	#if DEPTH_PACKING == 3200
		gl_FragColor = vec4( vec3( 1.0 - fragCoordZ ), opacity );
	#elif DEPTH_PACKING == 3201
		gl_FragColor = packDepthToRGBA( fragCoordZ );
	#elif DEPTH_PACKING == 3202
		gl_FragColor = vec4( packDepthToRGB( fragCoordZ ), 1.0 );
	#elif DEPTH_PACKING == 3203
		gl_FragColor = vec4( packDepthToRG( fragCoordZ ), 0.0, 1.0 );
	#endif
}`,pA=`#define DISTANCE
varying vec3 vWorldPosition;
#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <displacementmap_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	#include <batching_vertex>
	#include <skinbase_vertex>
	#include <morphinstance_vertex>
	#ifdef USE_DISPLACEMENTMAP
		#include <beginnormal_vertex>
		#include <morphnormal_vertex>
		#include <skinnormal_vertex>
	#endif
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <displacementmap_vertex>
	#include <project_vertex>
	#include <worldpos_vertex>
	#include <clipping_planes_vertex>
	vWorldPosition = worldPosition.xyz;
}`,mA=`#define DISTANCE
uniform vec3 referencePosition;
uniform float nearDistance;
uniform float farDistance;
varying vec3 vWorldPosition;
#include <common>
#include <packing>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <clipping_planes_pars_fragment>
void main () {
	vec4 diffuseColor = vec4( 1.0 );
	#include <clipping_planes_fragment>
	#include <map_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	float dist = length( vWorldPosition - referencePosition );
	dist = ( dist - nearDistance ) / ( farDistance - nearDistance );
	dist = saturate( dist );
	gl_FragColor = packDepthToRGBA( dist );
}`,gA=`varying vec3 vWorldDirection;
#include <common>
void main() {
	vWorldDirection = transformDirection( position, modelMatrix );
	#include <begin_vertex>
	#include <project_vertex>
}`,_A=`uniform sampler2D tEquirect;
varying vec3 vWorldDirection;
#include <common>
void main() {
	vec3 direction = normalize( vWorldDirection );
	vec2 sampleUV = equirectUv( direction );
	gl_FragColor = texture2D( tEquirect, sampleUV );
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
}`,vA=`uniform float scale;
attribute float lineDistance;
varying float vLineDistance;
#include <common>
#include <uv_pars_vertex>
#include <color_pars_vertex>
#include <fog_pars_vertex>
#include <morphtarget_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	vLineDistance = scale * lineDistance;
	#include <uv_vertex>
	#include <color_vertex>
	#include <morphinstance_vertex>
	#include <morphcolor_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	#include <fog_vertex>
}`,xA=`uniform vec3 diffuse;
uniform float opacity;
uniform float dashSize;
uniform float totalSize;
varying float vLineDistance;
#include <common>
#include <color_pars_fragment>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <fog_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	if ( mod( vLineDistance, totalSize ) > dashSize ) {
		discard;
	}
	vec3 outgoingLight = vec3( 0.0 );
	#include <logdepthbuf_fragment>
	#include <map_fragment>
	#include <color_fragment>
	outgoingLight = diffuseColor.rgb;
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
	#include <premultiplied_alpha_fragment>
}`,SA=`#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <envmap_pars_vertex>
#include <color_pars_vertex>
#include <fog_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	#include <color_vertex>
	#include <morphinstance_vertex>
	#include <morphcolor_vertex>
	#include <batching_vertex>
	#if defined ( USE_ENVMAP ) || defined ( USE_SKINNING )
		#include <beginnormal_vertex>
		#include <morphnormal_vertex>
		#include <skinbase_vertex>
		#include <skinnormal_vertex>
		#include <defaultnormal_vertex>
	#endif
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	#include <worldpos_vertex>
	#include <envmap_vertex>
	#include <fog_vertex>
}`,yA=`uniform vec3 diffuse;
uniform float opacity;
#ifndef FLAT_SHADED
	varying vec3 vNormal;
#endif
#include <common>
#include <dithering_pars_fragment>
#include <color_pars_fragment>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <aomap_pars_fragment>
#include <lightmap_pars_fragment>
#include <envmap_common_pars_fragment>
#include <envmap_pars_fragment>
#include <fog_pars_fragment>
#include <specularmap_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	#include <logdepthbuf_fragment>
	#include <map_fragment>
	#include <color_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	#include <specularmap_fragment>
	ReflectedLight reflectedLight = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
	#ifdef USE_LIGHTMAP
		vec4 lightMapTexel = texture2D( lightMap, vLightMapUv );
		reflectedLight.indirectDiffuse += lightMapTexel.rgb * lightMapIntensity * RECIPROCAL_PI;
	#else
		reflectedLight.indirectDiffuse += vec3( 1.0 );
	#endif
	#include <aomap_fragment>
	reflectedLight.indirectDiffuse *= diffuseColor.rgb;
	vec3 outgoingLight = reflectedLight.indirectDiffuse;
	#include <envmap_fragment>
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
	#include <premultiplied_alpha_fragment>
	#include <dithering_fragment>
}`,MA=`#define LAMBERT
varying vec3 vViewPosition;
#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <displacementmap_pars_vertex>
#include <envmap_pars_vertex>
#include <color_pars_vertex>
#include <fog_pars_vertex>
#include <normal_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <shadowmap_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	#include <color_vertex>
	#include <morphinstance_vertex>
	#include <morphcolor_vertex>
	#include <batching_vertex>
	#include <beginnormal_vertex>
	#include <morphnormal_vertex>
	#include <skinbase_vertex>
	#include <skinnormal_vertex>
	#include <defaultnormal_vertex>
	#include <normal_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <displacementmap_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	vViewPosition = - mvPosition.xyz;
	#include <worldpos_vertex>
	#include <envmap_vertex>
	#include <shadowmap_vertex>
	#include <fog_vertex>
}`,EA=`#define LAMBERT
uniform vec3 diffuse;
uniform vec3 emissive;
uniform float opacity;
#include <common>
#include <packing>
#include <dithering_pars_fragment>
#include <color_pars_fragment>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <aomap_pars_fragment>
#include <lightmap_pars_fragment>
#include <emissivemap_pars_fragment>
#include <envmap_common_pars_fragment>
#include <envmap_pars_fragment>
#include <fog_pars_fragment>
#include <bsdfs>
#include <lights_pars_begin>
#include <normal_pars_fragment>
#include <lights_lambert_pars_fragment>
#include <shadowmap_pars_fragment>
#include <bumpmap_pars_fragment>
#include <normalmap_pars_fragment>
#include <specularmap_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	ReflectedLight reflectedLight = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
	vec3 totalEmissiveRadiance = emissive;
	#include <logdepthbuf_fragment>
	#include <map_fragment>
	#include <color_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	#include <specularmap_fragment>
	#include <normal_fragment_begin>
	#include <normal_fragment_maps>
	#include <emissivemap_fragment>
	#include <lights_lambert_fragment>
	#include <lights_fragment_begin>
	#include <lights_fragment_maps>
	#include <lights_fragment_end>
	#include <aomap_fragment>
	vec3 outgoingLight = reflectedLight.directDiffuse + reflectedLight.indirectDiffuse + totalEmissiveRadiance;
	#include <envmap_fragment>
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
	#include <premultiplied_alpha_fragment>
	#include <dithering_fragment>
}`,TA=`#define MATCAP
varying vec3 vViewPosition;
#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <color_pars_vertex>
#include <displacementmap_pars_vertex>
#include <fog_pars_vertex>
#include <normal_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	#include <color_vertex>
	#include <morphinstance_vertex>
	#include <morphcolor_vertex>
	#include <batching_vertex>
	#include <beginnormal_vertex>
	#include <morphnormal_vertex>
	#include <skinbase_vertex>
	#include <skinnormal_vertex>
	#include <defaultnormal_vertex>
	#include <normal_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <displacementmap_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	#include <fog_vertex>
	vViewPosition = - mvPosition.xyz;
}`,bA=`#define MATCAP
uniform vec3 diffuse;
uniform float opacity;
uniform sampler2D matcap;
varying vec3 vViewPosition;
#include <common>
#include <dithering_pars_fragment>
#include <color_pars_fragment>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <fog_pars_fragment>
#include <normal_pars_fragment>
#include <bumpmap_pars_fragment>
#include <normalmap_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	#include <logdepthbuf_fragment>
	#include <map_fragment>
	#include <color_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	#include <normal_fragment_begin>
	#include <normal_fragment_maps>
	vec3 viewDir = normalize( vViewPosition );
	vec3 x = normalize( vec3( viewDir.z, 0.0, - viewDir.x ) );
	vec3 y = cross( viewDir, x );
	vec2 uv = vec2( dot( x, normal ), dot( y, normal ) ) * 0.495 + 0.5;
	#ifdef USE_MATCAP
		vec4 matcapColor = texture2D( matcap, uv );
	#else
		vec4 matcapColor = vec4( vec3( mix( 0.2, 0.8, uv.y ) ), 1.0 );
	#endif
	vec3 outgoingLight = diffuseColor.rgb * matcapColor.rgb;
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
	#include <premultiplied_alpha_fragment>
	#include <dithering_fragment>
}`,AA=`#define NORMAL
#if defined( FLAT_SHADED ) || defined( USE_BUMPMAP ) || defined( USE_NORMALMAP_TANGENTSPACE )
	varying vec3 vViewPosition;
#endif
#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <displacementmap_pars_vertex>
#include <normal_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	#include <batching_vertex>
	#include <beginnormal_vertex>
	#include <morphinstance_vertex>
	#include <morphnormal_vertex>
	#include <skinbase_vertex>
	#include <skinnormal_vertex>
	#include <defaultnormal_vertex>
	#include <normal_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <displacementmap_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
#if defined( FLAT_SHADED ) || defined( USE_BUMPMAP ) || defined( USE_NORMALMAP_TANGENTSPACE )
	vViewPosition = - mvPosition.xyz;
#endif
}`,RA=`#define NORMAL
uniform float opacity;
#if defined( FLAT_SHADED ) || defined( USE_BUMPMAP ) || defined( USE_NORMALMAP_TANGENTSPACE )
	varying vec3 vViewPosition;
#endif
#include <packing>
#include <uv_pars_fragment>
#include <normal_pars_fragment>
#include <bumpmap_pars_fragment>
#include <normalmap_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( 0.0, 0.0, 0.0, opacity );
	#include <clipping_planes_fragment>
	#include <logdepthbuf_fragment>
	#include <normal_fragment_begin>
	#include <normal_fragment_maps>
	gl_FragColor = vec4( packNormalToRGB( normal ), diffuseColor.a );
	#ifdef OPAQUE
		gl_FragColor.a = 1.0;
	#endif
}`,CA=`#define PHONG
varying vec3 vViewPosition;
#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <displacementmap_pars_vertex>
#include <envmap_pars_vertex>
#include <color_pars_vertex>
#include <fog_pars_vertex>
#include <normal_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <shadowmap_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	#include <color_vertex>
	#include <morphcolor_vertex>
	#include <batching_vertex>
	#include <beginnormal_vertex>
	#include <morphinstance_vertex>
	#include <morphnormal_vertex>
	#include <skinbase_vertex>
	#include <skinnormal_vertex>
	#include <defaultnormal_vertex>
	#include <normal_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <displacementmap_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	vViewPosition = - mvPosition.xyz;
	#include <worldpos_vertex>
	#include <envmap_vertex>
	#include <shadowmap_vertex>
	#include <fog_vertex>
}`,wA=`#define PHONG
uniform vec3 diffuse;
uniform vec3 emissive;
uniform vec3 specular;
uniform float shininess;
uniform float opacity;
#include <common>
#include <packing>
#include <dithering_pars_fragment>
#include <color_pars_fragment>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <aomap_pars_fragment>
#include <lightmap_pars_fragment>
#include <emissivemap_pars_fragment>
#include <envmap_common_pars_fragment>
#include <envmap_pars_fragment>
#include <fog_pars_fragment>
#include <bsdfs>
#include <lights_pars_begin>
#include <normal_pars_fragment>
#include <lights_phong_pars_fragment>
#include <shadowmap_pars_fragment>
#include <bumpmap_pars_fragment>
#include <normalmap_pars_fragment>
#include <specularmap_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	ReflectedLight reflectedLight = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
	vec3 totalEmissiveRadiance = emissive;
	#include <logdepthbuf_fragment>
	#include <map_fragment>
	#include <color_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	#include <specularmap_fragment>
	#include <normal_fragment_begin>
	#include <normal_fragment_maps>
	#include <emissivemap_fragment>
	#include <lights_phong_fragment>
	#include <lights_fragment_begin>
	#include <lights_fragment_maps>
	#include <lights_fragment_end>
	#include <aomap_fragment>
	vec3 outgoingLight = reflectedLight.directDiffuse + reflectedLight.indirectDiffuse + reflectedLight.directSpecular + reflectedLight.indirectSpecular + totalEmissiveRadiance;
	#include <envmap_fragment>
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
	#include <premultiplied_alpha_fragment>
	#include <dithering_fragment>
}`,DA=`#define STANDARD
varying vec3 vViewPosition;
#ifdef USE_TRANSMISSION
	varying vec3 vWorldPosition;
#endif
#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <displacementmap_pars_vertex>
#include <color_pars_vertex>
#include <fog_pars_vertex>
#include <normal_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <shadowmap_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	#include <color_vertex>
	#include <morphinstance_vertex>
	#include <morphcolor_vertex>
	#include <batching_vertex>
	#include <beginnormal_vertex>
	#include <morphnormal_vertex>
	#include <skinbase_vertex>
	#include <skinnormal_vertex>
	#include <defaultnormal_vertex>
	#include <normal_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <displacementmap_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	vViewPosition = - mvPosition.xyz;
	#include <worldpos_vertex>
	#include <shadowmap_vertex>
	#include <fog_vertex>
#ifdef USE_TRANSMISSION
	vWorldPosition = worldPosition.xyz;
#endif
}`,UA=`#define STANDARD
#ifdef PHYSICAL
	#define IOR
	#define USE_SPECULAR
#endif
uniform vec3 diffuse;
uniform vec3 emissive;
uniform float roughness;
uniform float metalness;
uniform float opacity;
#ifdef IOR
	uniform float ior;
#endif
#ifdef USE_SPECULAR
	uniform float specularIntensity;
	uniform vec3 specularColor;
	#ifdef USE_SPECULAR_COLORMAP
		uniform sampler2D specularColorMap;
	#endif
	#ifdef USE_SPECULAR_INTENSITYMAP
		uniform sampler2D specularIntensityMap;
	#endif
#endif
#ifdef USE_CLEARCOAT
	uniform float clearcoat;
	uniform float clearcoatRoughness;
#endif
#ifdef USE_DISPERSION
	uniform float dispersion;
#endif
#ifdef USE_IRIDESCENCE
	uniform float iridescence;
	uniform float iridescenceIOR;
	uniform float iridescenceThicknessMinimum;
	uniform float iridescenceThicknessMaximum;
#endif
#ifdef USE_SHEEN
	uniform vec3 sheenColor;
	uniform float sheenRoughness;
	#ifdef USE_SHEEN_COLORMAP
		uniform sampler2D sheenColorMap;
	#endif
	#ifdef USE_SHEEN_ROUGHNESSMAP
		uniform sampler2D sheenRoughnessMap;
	#endif
#endif
#ifdef USE_ANISOTROPY
	uniform vec2 anisotropyVector;
	#ifdef USE_ANISOTROPYMAP
		uniform sampler2D anisotropyMap;
	#endif
#endif
varying vec3 vViewPosition;
#include <common>
#include <packing>
#include <dithering_pars_fragment>
#include <color_pars_fragment>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <aomap_pars_fragment>
#include <lightmap_pars_fragment>
#include <emissivemap_pars_fragment>
#include <iridescence_fragment>
#include <cube_uv_reflection_fragment>
#include <envmap_common_pars_fragment>
#include <envmap_physical_pars_fragment>
#include <fog_pars_fragment>
#include <lights_pars_begin>
#include <normal_pars_fragment>
#include <lights_physical_pars_fragment>
#include <transmission_pars_fragment>
#include <shadowmap_pars_fragment>
#include <bumpmap_pars_fragment>
#include <normalmap_pars_fragment>
#include <clearcoat_pars_fragment>
#include <iridescence_pars_fragment>
#include <roughnessmap_pars_fragment>
#include <metalnessmap_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	ReflectedLight reflectedLight = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
	vec3 totalEmissiveRadiance = emissive;
	#include <logdepthbuf_fragment>
	#include <map_fragment>
	#include <color_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	#include <roughnessmap_fragment>
	#include <metalnessmap_fragment>
	#include <normal_fragment_begin>
	#include <normal_fragment_maps>
	#include <clearcoat_normal_fragment_begin>
	#include <clearcoat_normal_fragment_maps>
	#include <emissivemap_fragment>
	#include <lights_physical_fragment>
	#include <lights_fragment_begin>
	#include <lights_fragment_maps>
	#include <lights_fragment_end>
	#include <aomap_fragment>
	vec3 totalDiffuse = reflectedLight.directDiffuse + reflectedLight.indirectDiffuse;
	vec3 totalSpecular = reflectedLight.directSpecular + reflectedLight.indirectSpecular;
	#include <transmission_fragment>
	vec3 outgoingLight = totalDiffuse + totalSpecular + totalEmissiveRadiance;
	#ifdef USE_SHEEN
		float sheenEnergyComp = 1.0 - 0.157 * max3( material.sheenColor );
		outgoingLight = outgoingLight * sheenEnergyComp + sheenSpecularDirect + sheenSpecularIndirect;
	#endif
	#ifdef USE_CLEARCOAT
		float dotNVcc = saturate( dot( geometryClearcoatNormal, geometryViewDir ) );
		vec3 Fcc = F_Schlick( material.clearcoatF0, material.clearcoatF90, dotNVcc );
		outgoingLight = outgoingLight * ( 1.0 - material.clearcoat * Fcc ) + ( clearcoatSpecularDirect + clearcoatSpecularIndirect ) * material.clearcoat;
	#endif
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
	#include <premultiplied_alpha_fragment>
	#include <dithering_fragment>
}`,NA=`#define TOON
varying vec3 vViewPosition;
#include <common>
#include <batching_pars_vertex>
#include <uv_pars_vertex>
#include <displacementmap_pars_vertex>
#include <color_pars_vertex>
#include <fog_pars_vertex>
#include <normal_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <shadowmap_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	#include <color_vertex>
	#include <morphinstance_vertex>
	#include <morphcolor_vertex>
	#include <batching_vertex>
	#include <beginnormal_vertex>
	#include <morphnormal_vertex>
	#include <skinbase_vertex>
	#include <skinnormal_vertex>
	#include <defaultnormal_vertex>
	#include <normal_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <displacementmap_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	vViewPosition = - mvPosition.xyz;
	#include <worldpos_vertex>
	#include <shadowmap_vertex>
	#include <fog_vertex>
}`,LA=`#define TOON
uniform vec3 diffuse;
uniform vec3 emissive;
uniform float opacity;
#include <common>
#include <packing>
#include <dithering_pars_fragment>
#include <color_pars_fragment>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <aomap_pars_fragment>
#include <lightmap_pars_fragment>
#include <emissivemap_pars_fragment>
#include <gradientmap_pars_fragment>
#include <fog_pars_fragment>
#include <bsdfs>
#include <lights_pars_begin>
#include <normal_pars_fragment>
#include <lights_toon_pars_fragment>
#include <shadowmap_pars_fragment>
#include <bumpmap_pars_fragment>
#include <normalmap_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	ReflectedLight reflectedLight = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
	vec3 totalEmissiveRadiance = emissive;
	#include <logdepthbuf_fragment>
	#include <map_fragment>
	#include <color_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	#include <normal_fragment_begin>
	#include <normal_fragment_maps>
	#include <emissivemap_fragment>
	#include <lights_toon_fragment>
	#include <lights_fragment_begin>
	#include <lights_fragment_maps>
	#include <lights_fragment_end>
	#include <aomap_fragment>
	vec3 outgoingLight = reflectedLight.directDiffuse + reflectedLight.indirectDiffuse + totalEmissiveRadiance;
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
	#include <premultiplied_alpha_fragment>
	#include <dithering_fragment>
}`,OA=`uniform float size;
uniform float scale;
#include <common>
#include <color_pars_vertex>
#include <fog_pars_vertex>
#include <morphtarget_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
#ifdef USE_POINTS_UV
	varying vec2 vUv;
	uniform mat3 uvTransform;
#endif
void main() {
	#ifdef USE_POINTS_UV
		vUv = ( uvTransform * vec3( uv, 1 ) ).xy;
	#endif
	#include <color_vertex>
	#include <morphinstance_vertex>
	#include <morphcolor_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <project_vertex>
	gl_PointSize = size;
	#ifdef USE_SIZEATTENUATION
		bool isPerspective = isPerspectiveMatrix( projectionMatrix );
		if ( isPerspective ) gl_PointSize *= ( scale / - mvPosition.z );
	#endif
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	#include <worldpos_vertex>
	#include <fog_vertex>
}`,PA=`uniform vec3 diffuse;
uniform float opacity;
#include <common>
#include <color_pars_fragment>
#include <map_particle_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <fog_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	vec3 outgoingLight = vec3( 0.0 );
	#include <logdepthbuf_fragment>
	#include <map_particle_fragment>
	#include <color_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	outgoingLight = diffuseColor.rgb;
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
	#include <premultiplied_alpha_fragment>
}`,zA=`#include <common>
#include <batching_pars_vertex>
#include <fog_pars_vertex>
#include <morphtarget_pars_vertex>
#include <skinning_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <shadowmap_pars_vertex>
void main() {
	#include <batching_vertex>
	#include <beginnormal_vertex>
	#include <morphinstance_vertex>
	#include <morphnormal_vertex>
	#include <skinbase_vertex>
	#include <skinnormal_vertex>
	#include <defaultnormal_vertex>
	#include <begin_vertex>
	#include <morphtarget_vertex>
	#include <skinning_vertex>
	#include <project_vertex>
	#include <logdepthbuf_vertex>
	#include <worldpos_vertex>
	#include <shadowmap_vertex>
	#include <fog_vertex>
}`,IA=`uniform vec3 color;
uniform float opacity;
#include <common>
#include <packing>
#include <fog_pars_fragment>
#include <bsdfs>
#include <lights_pars_begin>
#include <logdepthbuf_pars_fragment>
#include <shadowmap_pars_fragment>
#include <shadowmask_pars_fragment>
void main() {
	#include <logdepthbuf_fragment>
	gl_FragColor = vec4( color, opacity * ( 1.0 - getShadowMask() ) );
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
}`,BA=`uniform float rotation;
uniform vec2 center;
#include <common>
#include <uv_pars_vertex>
#include <fog_pars_vertex>
#include <logdepthbuf_pars_vertex>
#include <clipping_planes_pars_vertex>
void main() {
	#include <uv_vertex>
	vec4 mvPosition = modelViewMatrix[ 3 ];
	vec2 scale = vec2( length( modelMatrix[ 0 ].xyz ), length( modelMatrix[ 1 ].xyz ) );
	#ifndef USE_SIZEATTENUATION
		bool isPerspective = isPerspectiveMatrix( projectionMatrix );
		if ( isPerspective ) scale *= - mvPosition.z;
	#endif
	vec2 alignedPosition = ( position.xy - ( center - vec2( 0.5 ) ) ) * scale;
	vec2 rotatedPosition;
	rotatedPosition.x = cos( rotation ) * alignedPosition.x - sin( rotation ) * alignedPosition.y;
	rotatedPosition.y = sin( rotation ) * alignedPosition.x + cos( rotation ) * alignedPosition.y;
	mvPosition.xy += rotatedPosition;
	gl_Position = projectionMatrix * mvPosition;
	#include <logdepthbuf_vertex>
	#include <clipping_planes_vertex>
	#include <fog_vertex>
}`,FA=`uniform vec3 diffuse;
uniform float opacity;
#include <common>
#include <uv_pars_fragment>
#include <map_pars_fragment>
#include <alphamap_pars_fragment>
#include <alphatest_pars_fragment>
#include <alphahash_pars_fragment>
#include <fog_pars_fragment>
#include <logdepthbuf_pars_fragment>
#include <clipping_planes_pars_fragment>
void main() {
	vec4 diffuseColor = vec4( diffuse, opacity );
	#include <clipping_planes_fragment>
	vec3 outgoingLight = vec3( 0.0 );
	#include <logdepthbuf_fragment>
	#include <map_fragment>
	#include <alphamap_fragment>
	#include <alphatest_fragment>
	#include <alphahash_fragment>
	outgoingLight = diffuseColor.rgb;
	#include <opaque_fragment>
	#include <tonemapping_fragment>
	#include <colorspace_fragment>
	#include <fog_fragment>
}`,de={alphahash_fragment:ob,alphahash_pars_fragment:lb,alphamap_fragment:cb,alphamap_pars_fragment:ub,alphatest_fragment:fb,alphatest_pars_fragment:hb,aomap_fragment:db,aomap_pars_fragment:pb,batching_pars_vertex:mb,batching_vertex:gb,begin_vertex:_b,beginnormal_vertex:vb,bsdfs:xb,iridescence_fragment:Sb,bumpmap_pars_fragment:yb,clipping_planes_fragment:Mb,clipping_planes_pars_fragment:Eb,clipping_planes_pars_vertex:Tb,clipping_planes_vertex:bb,color_fragment:Ab,color_pars_fragment:Rb,color_pars_vertex:Cb,color_vertex:wb,common:Db,cube_uv_reflection_fragment:Ub,defaultnormal_vertex:Nb,displacementmap_pars_vertex:Lb,displacementmap_vertex:Ob,emissivemap_fragment:Pb,emissivemap_pars_fragment:zb,colorspace_fragment:Ib,colorspace_pars_fragment:Bb,envmap_fragment:Fb,envmap_common_pars_fragment:Hb,envmap_pars_fragment:Gb,envmap_pars_vertex:Vb,envmap_physical_pars_fragment:$b,envmap_vertex:kb,fog_vertex:Xb,fog_pars_vertex:qb,fog_fragment:Yb,fog_pars_fragment:Wb,gradientmap_pars_fragment:jb,lightmap_pars_fragment:Zb,lights_lambert_fragment:Kb,lights_lambert_pars_fragment:Qb,lights_pars_begin:Jb,lights_toon_fragment:t1,lights_toon_pars_fragment:e1,lights_phong_fragment:n1,lights_phong_pars_fragment:i1,lights_physical_fragment:a1,lights_physical_pars_fragment:r1,lights_fragment_begin:s1,lights_fragment_maps:o1,lights_fragment_end:l1,logdepthbuf_fragment:c1,logdepthbuf_pars_fragment:u1,logdepthbuf_pars_vertex:f1,logdepthbuf_vertex:h1,map_fragment:d1,map_pars_fragment:p1,map_particle_fragment:m1,map_particle_pars_fragment:g1,metalnessmap_fragment:_1,metalnessmap_pars_fragment:v1,morphinstance_vertex:x1,morphcolor_vertex:S1,morphnormal_vertex:y1,morphtarget_pars_vertex:M1,morphtarget_vertex:E1,normal_fragment_begin:T1,normal_fragment_maps:b1,normal_pars_fragment:A1,normal_pars_vertex:R1,normal_vertex:C1,normalmap_pars_fragment:w1,clearcoat_normal_fragment_begin:D1,clearcoat_normal_fragment_maps:U1,clearcoat_pars_fragment:N1,iridescence_pars_fragment:L1,opaque_fragment:O1,packing:P1,premultiplied_alpha_fragment:z1,project_vertex:I1,dithering_fragment:B1,dithering_pars_fragment:F1,roughnessmap_fragment:H1,roughnessmap_pars_fragment:G1,shadowmap_pars_fragment:V1,shadowmap_pars_vertex:k1,shadowmap_vertex:X1,shadowmask_pars_fragment:q1,skinbase_vertex:Y1,skinning_pars_vertex:W1,skinning_vertex:j1,skinnormal_vertex:Z1,specularmap_fragment:K1,specularmap_pars_fragment:Q1,tonemapping_fragment:J1,tonemapping_pars_fragment:$1,transmission_fragment:tA,transmission_pars_fragment:eA,uv_pars_fragment:nA,uv_pars_vertex:iA,uv_vertex:aA,worldpos_vertex:rA,background_vert:sA,background_frag:oA,backgroundCube_vert:lA,backgroundCube_frag:cA,cube_vert:uA,cube_frag:fA,depth_vert:hA,depth_frag:dA,distanceRGBA_vert:pA,distanceRGBA_frag:mA,equirect_vert:gA,equirect_frag:_A,linedashed_vert:vA,linedashed_frag:xA,meshbasic_vert:SA,meshbasic_frag:yA,meshlambert_vert:MA,meshlambert_frag:EA,meshmatcap_vert:TA,meshmatcap_frag:bA,meshnormal_vert:AA,meshnormal_frag:RA,meshphong_vert:CA,meshphong_frag:wA,meshphysical_vert:DA,meshphysical_frag:UA,meshtoon_vert:NA,meshtoon_frag:LA,points_vert:OA,points_frag:PA,shadow_vert:zA,shadow_frag:IA,sprite_vert:BA,sprite_frag:FA},Nt={common:{diffuse:{value:new Ee(16777215)},opacity:{value:1},map:{value:null},mapTransform:{value:new fe},alphaMap:{value:null},alphaMapTransform:{value:new fe},alphaTest:{value:0}},specularmap:{specularMap:{value:null},specularMapTransform:{value:new fe}},envmap:{envMap:{value:null},envMapRotation:{value:new fe},flipEnvMap:{value:-1},reflectivity:{value:1},ior:{value:1.5},refractionRatio:{value:.98}},aomap:{aoMap:{value:null},aoMapIntensity:{value:1},aoMapTransform:{value:new fe}},lightmap:{lightMap:{value:null},lightMapIntensity:{value:1},lightMapTransform:{value:new fe}},bumpmap:{bumpMap:{value:null},bumpMapTransform:{value:new fe},bumpScale:{value:1}},normalmap:{normalMap:{value:null},normalMapTransform:{value:new fe},normalScale:{value:new Ue(1,1)}},displacementmap:{displacementMap:{value:null},displacementMapTransform:{value:new fe},displacementScale:{value:1},displacementBias:{value:0}},emissivemap:{emissiveMap:{value:null},emissiveMapTransform:{value:new fe}},metalnessmap:{metalnessMap:{value:null},metalnessMapTransform:{value:new fe}},roughnessmap:{roughnessMap:{value:null},roughnessMapTransform:{value:new fe}},gradientmap:{gradientMap:{value:null}},fog:{fogDensity:{value:25e-5},fogNear:{value:1},fogFar:{value:2e3},fogColor:{value:new Ee(16777215)}},lights:{ambientLightColor:{value:[]},lightProbe:{value:[]},directionalLights:{value:[],properties:{direction:{},color:{}}},directionalLightShadows:{value:[],properties:{shadowIntensity:1,shadowBias:{},shadowNormalBias:{},shadowRadius:{},shadowMapSize:{}}},directionalShadowMap:{value:[]},directionalShadowMatrix:{value:[]},spotLights:{value:[],properties:{color:{},position:{},direction:{},distance:{},coneCos:{},penumbraCos:{},decay:{}}},spotLightShadows:{value:[],properties:{shadowIntensity:1,shadowBias:{},shadowNormalBias:{},shadowRadius:{},shadowMapSize:{}}},spotLightMap:{value:[]},spotShadowMap:{value:[]},spotLightMatrix:{value:[]},pointLights:{value:[],properties:{color:{},position:{},decay:{},distance:{}}},pointLightShadows:{value:[],properties:{shadowIntensity:1,shadowBias:{},shadowNormalBias:{},shadowRadius:{},shadowMapSize:{},shadowCameraNear:{},shadowCameraFar:{}}},pointShadowMap:{value:[]},pointShadowMatrix:{value:[]},hemisphereLights:{value:[],properties:{direction:{},skyColor:{},groundColor:{}}},rectAreaLights:{value:[],properties:{color:{},position:{},width:{},height:{}}},ltc_1:{value:null},ltc_2:{value:null}},points:{diffuse:{value:new Ee(16777215)},opacity:{value:1},size:{value:1},scale:{value:1},map:{value:null},alphaMap:{value:null},alphaMapTransform:{value:new fe},alphaTest:{value:0},uvTransform:{value:new fe}},sprite:{diffuse:{value:new Ee(16777215)},opacity:{value:1},center:{value:new Ue(.5,.5)},rotation:{value:0},map:{value:null},mapTransform:{value:new fe},alphaMap:{value:null},alphaMapTransform:{value:new fe},alphaTest:{value:0}}},Wi={basic:{uniforms:In([Nt.common,Nt.specularmap,Nt.envmap,Nt.aomap,Nt.lightmap,Nt.fog]),vertexShader:de.meshbasic_vert,fragmentShader:de.meshbasic_frag},lambert:{uniforms:In([Nt.common,Nt.specularmap,Nt.envmap,Nt.aomap,Nt.lightmap,Nt.emissivemap,Nt.bumpmap,Nt.normalmap,Nt.displacementmap,Nt.fog,Nt.lights,{emissive:{value:new Ee(0)}}]),vertexShader:de.meshlambert_vert,fragmentShader:de.meshlambert_frag},phong:{uniforms:In([Nt.common,Nt.specularmap,Nt.envmap,Nt.aomap,Nt.lightmap,Nt.emissivemap,Nt.bumpmap,Nt.normalmap,Nt.displacementmap,Nt.fog,Nt.lights,{emissive:{value:new Ee(0)},specular:{value:new Ee(1118481)},shininess:{value:30}}]),vertexShader:de.meshphong_vert,fragmentShader:de.meshphong_frag},standard:{uniforms:In([Nt.common,Nt.envmap,Nt.aomap,Nt.lightmap,Nt.emissivemap,Nt.bumpmap,Nt.normalmap,Nt.displacementmap,Nt.roughnessmap,Nt.metalnessmap,Nt.fog,Nt.lights,{emissive:{value:new Ee(0)},roughness:{value:1},metalness:{value:0},envMapIntensity:{value:1}}]),vertexShader:de.meshphysical_vert,fragmentShader:de.meshphysical_frag},toon:{uniforms:In([Nt.common,Nt.aomap,Nt.lightmap,Nt.emissivemap,Nt.bumpmap,Nt.normalmap,Nt.displacementmap,Nt.gradientmap,Nt.fog,Nt.lights,{emissive:{value:new Ee(0)}}]),vertexShader:de.meshtoon_vert,fragmentShader:de.meshtoon_frag},matcap:{uniforms:In([Nt.common,Nt.bumpmap,Nt.normalmap,Nt.displacementmap,Nt.fog,{matcap:{value:null}}]),vertexShader:de.meshmatcap_vert,fragmentShader:de.meshmatcap_frag},points:{uniforms:In([Nt.points,Nt.fog]),vertexShader:de.points_vert,fragmentShader:de.points_frag},dashed:{uniforms:In([Nt.common,Nt.fog,{scale:{value:1},dashSize:{value:1},totalSize:{value:2}}]),vertexShader:de.linedashed_vert,fragmentShader:de.linedashed_frag},depth:{uniforms:In([Nt.common,Nt.displacementmap]),vertexShader:de.depth_vert,fragmentShader:de.depth_frag},normal:{uniforms:In([Nt.common,Nt.bumpmap,Nt.normalmap,Nt.displacementmap,{opacity:{value:1}}]),vertexShader:de.meshnormal_vert,fragmentShader:de.meshnormal_frag},sprite:{uniforms:In([Nt.sprite,Nt.fog]),vertexShader:de.sprite_vert,fragmentShader:de.sprite_frag},background:{uniforms:{uvTransform:{value:new fe},t2D:{value:null},backgroundIntensity:{value:1}},vertexShader:de.background_vert,fragmentShader:de.background_frag},backgroundCube:{uniforms:{envMap:{value:null},flipEnvMap:{value:-1},backgroundBlurriness:{value:0},backgroundIntensity:{value:1},backgroundRotation:{value:new fe}},vertexShader:de.backgroundCube_vert,fragmentShader:de.backgroundCube_frag},cube:{uniforms:{tCube:{value:null},tFlip:{value:-1},opacity:{value:1}},vertexShader:de.cube_vert,fragmentShader:de.cube_frag},equirect:{uniforms:{tEquirect:{value:null}},vertexShader:de.equirect_vert,fragmentShader:de.equirect_frag},distanceRGBA:{uniforms:In([Nt.common,Nt.displacementmap,{referencePosition:{value:new rt},nearDistance:{value:1},farDistance:{value:1e3}}]),vertexShader:de.distanceRGBA_vert,fragmentShader:de.distanceRGBA_frag},shadow:{uniforms:In([Nt.lights,Nt.fog,{color:{value:new Ee(0)},opacity:{value:1}}]),vertexShader:de.shadow_vert,fragmentShader:de.shadow_frag}};Wi.physical={uniforms:In([Wi.standard.uniforms,{clearcoat:{value:0},clearcoatMap:{value:null},clearcoatMapTransform:{value:new fe},clearcoatNormalMap:{value:null},clearcoatNormalMapTransform:{value:new fe},clearcoatNormalScale:{value:new Ue(1,1)},clearcoatRoughness:{value:0},clearcoatRoughnessMap:{value:null},clearcoatRoughnessMapTransform:{value:new fe},dispersion:{value:0},iridescence:{value:0},iridescenceMap:{value:null},iridescenceMapTransform:{value:new fe},iridescenceIOR:{value:1.3},iridescenceThicknessMinimum:{value:100},iridescenceThicknessMaximum:{value:400},iridescenceThicknessMap:{value:null},iridescenceThicknessMapTransform:{value:new fe},sheen:{value:0},sheenColor:{value:new Ee(0)},sheenColorMap:{value:null},sheenColorMapTransform:{value:new fe},sheenRoughness:{value:1},sheenRoughnessMap:{value:null},sheenRoughnessMapTransform:{value:new fe},transmission:{value:0},transmissionMap:{value:null},transmissionMapTransform:{value:new fe},transmissionSamplerSize:{value:new Ue},transmissionSamplerMap:{value:null},thickness:{value:0},thicknessMap:{value:null},thicknessMapTransform:{value:new fe},attenuationDistance:{value:0},attenuationColor:{value:new Ee(0)},specularColor:{value:new Ee(1,1,1)},specularColorMap:{value:null},specularColorMapTransform:{value:new fe},specularIntensity:{value:1},specularIntensityMap:{value:null},specularIntensityMapTransform:{value:new fe},anisotropyVector:{value:new Ue},anisotropyMap:{value:null},anisotropyMapTransform:{value:new fe}}]),vertexShader:de.meshphysical_vert,fragmentShader:de.meshphysical_frag};const uu={r:0,b:0,g:0},Vr=new Zi,HA=new We;function GA(o,e,i,s,l,f,h){const d=new Ee(0);let p=f===!0?0:1,_,v,g=null,S=0,M=null;function b(z){let P=z.isScene===!0?z.background:null;return P&&P.isTexture&&(P=(z.backgroundBlurriness>0?i:e).get(P)),P}function C(z){let P=!1;const U=b(z);U===null?x(d,p):U&&U.isColor&&(x(U,1),P=!0);const nt=o.xr.getEnvironmentBlendMode();nt==="additive"?s.buffers.color.setClear(0,0,0,1,h):nt==="alpha-blend"&&s.buffers.color.setClear(0,0,0,0,h),(o.autoClear||P)&&(s.buffers.depth.setTest(!0),s.buffers.depth.setMask(!0),s.buffers.color.setMask(!0),o.clear(o.autoClearColor,o.autoClearDepth,o.autoClearStencil))}function y(z,P){const U=b(P);U&&(U.isCubeTexture||U.mapping===Ru)?(v===void 0&&(v=new Li(new xl(1,1,1),new dr({name:"BackgroundCubeMaterial",uniforms:so(Wi.backgroundCube.uniforms),vertexShader:Wi.backgroundCube.vertexShader,fragmentShader:Wi.backgroundCube.fragmentShader,side:Yn,depthTest:!1,depthWrite:!1,fog:!1})),v.geometry.deleteAttribute("normal"),v.geometry.deleteAttribute("uv"),v.onBeforeRender=function(nt,G,O){this.matrixWorld.copyPosition(O.matrixWorld)},Object.defineProperty(v.material,"envMap",{get:function(){return this.uniforms.envMap.value}}),l.update(v)),Vr.copy(P.backgroundRotation),Vr.x*=-1,Vr.y*=-1,Vr.z*=-1,U.isCubeTexture&&U.isRenderTargetTexture===!1&&(Vr.y*=-1,Vr.z*=-1),v.material.uniforms.envMap.value=U,v.material.uniforms.flipEnvMap.value=U.isCubeTexture&&U.isRenderTargetTexture===!1?-1:1,v.material.uniforms.backgroundBlurriness.value=P.backgroundBlurriness,v.material.uniforms.backgroundIntensity.value=P.backgroundIntensity,v.material.uniforms.backgroundRotation.value.setFromMatrix4(HA.makeRotationFromEuler(Vr)),v.material.toneMapped=Ce.getTransfer(U.colorSpace)!==Fe,(g!==U||S!==U.version||M!==o.toneMapping)&&(v.material.needsUpdate=!0,g=U,S=U.version,M=o.toneMapping),v.layers.enableAll(),z.unshift(v,v.geometry,v.material,0,0,null)):U&&U.isTexture&&(_===void 0&&(_=new Li(new Du(2,2),new dr({name:"BackgroundMaterial",uniforms:so(Wi.background.uniforms),vertexShader:Wi.background.vertexShader,fragmentShader:Wi.background.fragmentShader,side:hr,depthTest:!1,depthWrite:!1,fog:!1})),_.geometry.deleteAttribute("normal"),Object.defineProperty(_.material,"map",{get:function(){return this.uniforms.t2D.value}}),l.update(_)),_.material.uniforms.t2D.value=U,_.material.uniforms.backgroundIntensity.value=P.backgroundIntensity,_.material.toneMapped=Ce.getTransfer(U.colorSpace)!==Fe,U.matrixAutoUpdate===!0&&U.updateMatrix(),_.material.uniforms.uvTransform.value.copy(U.matrix),(g!==U||S!==U.version||M!==o.toneMapping)&&(_.material.needsUpdate=!0,g=U,S=U.version,M=o.toneMapping),_.layers.enableAll(),z.unshift(_,_.geometry,_.material,0,0,null))}function x(z,P){z.getRGB(uu,tS(o)),s.buffers.color.setClear(uu.r,uu.g,uu.b,P,h)}return{getClearColor:function(){return d},setClearColor:function(z,P=1){d.set(z),p=P,x(d,p)},getClearAlpha:function(){return p},setClearAlpha:function(z){p=z,x(d,p)},render:C,addToRenderList:y}}function VA(o,e){const i=o.getParameter(o.MAX_VERTEX_ATTRIBS),s={},l=S(null);let f=l,h=!1;function d(w,B,ut,ct,gt){let st=!1;const q=g(ct,ut,B);f!==q&&(f=q,_(f.object)),st=M(w,ct,ut,gt),st&&b(w,ct,ut,gt),gt!==null&&e.update(gt,o.ELEMENT_ARRAY_BUFFER),(st||h)&&(h=!1,U(w,B,ut,ct),gt!==null&&o.bindBuffer(o.ELEMENT_ARRAY_BUFFER,e.get(gt).buffer))}function p(){return o.createVertexArray()}function _(w){return o.bindVertexArray(w)}function v(w){return o.deleteVertexArray(w)}function g(w,B,ut){const ct=ut.wireframe===!0;let gt=s[w.id];gt===void 0&&(gt={},s[w.id]=gt);let st=gt[B.id];st===void 0&&(st={},gt[B.id]=st);let q=st[ct];return q===void 0&&(q=S(p()),st[ct]=q),q}function S(w){const B=[],ut=[],ct=[];for(let gt=0;gt<i;gt++)B[gt]=0,ut[gt]=0,ct[gt]=0;return{geometry:null,program:null,wireframe:!1,newAttributes:B,enabledAttributes:ut,attributeDivisors:ct,object:w,attributes:{},index:null}}function M(w,B,ut,ct){const gt=f.attributes,st=B.attributes;let q=0;const it=ut.getAttributes();for(const j in it)if(it[j].location>=0){const yt=gt[j];let Gt=st[j];if(Gt===void 0&&(j==="instanceMatrix"&&w.instanceMatrix&&(Gt=w.instanceMatrix),j==="instanceColor"&&w.instanceColor&&(Gt=w.instanceColor)),yt===void 0||yt.attribute!==Gt||Gt&&yt.data!==Gt.data)return!0;q++}return f.attributesNum!==q||f.index!==ct}function b(w,B,ut,ct){const gt={},st=B.attributes;let q=0;const it=ut.getAttributes();for(const j in it)if(it[j].location>=0){let yt=st[j];yt===void 0&&(j==="instanceMatrix"&&w.instanceMatrix&&(yt=w.instanceMatrix),j==="instanceColor"&&w.instanceColor&&(yt=w.instanceColor));const Gt={};Gt.attribute=yt,yt&&yt.data&&(Gt.data=yt.data),gt[j]=Gt,q++}f.attributes=gt,f.attributesNum=q,f.index=ct}function C(){const w=f.newAttributes;for(let B=0,ut=w.length;B<ut;B++)w[B]=0}function y(w){x(w,0)}function x(w,B){const ut=f.newAttributes,ct=f.enabledAttributes,gt=f.attributeDivisors;ut[w]=1,ct[w]===0&&(o.enableVertexAttribArray(w),ct[w]=1),gt[w]!==B&&(o.vertexAttribDivisor(w,B),gt[w]=B)}function z(){const w=f.newAttributes,B=f.enabledAttributes;for(let ut=0,ct=B.length;ut<ct;ut++)B[ut]!==w[ut]&&(o.disableVertexAttribArray(ut),B[ut]=0)}function P(w,B,ut,ct,gt,st,q){q===!0?o.vertexAttribIPointer(w,B,ut,gt,st):o.vertexAttribPointer(w,B,ut,ct,gt,st)}function U(w,B,ut,ct){C();const gt=ct.attributes,st=ut.getAttributes(),q=B.defaultAttributeValues;for(const it in st){const j=st[it];if(j.location>=0){let St=gt[it];if(St===void 0&&(it==="instanceMatrix"&&w.instanceMatrix&&(St=w.instanceMatrix),it==="instanceColor"&&w.instanceColor&&(St=w.instanceColor)),St!==void 0){const yt=St.normalized,Gt=St.itemSize,ne=e.get(St);if(ne===void 0)continue;const Dt=ne.buffer,A=ne.type,H=ne.bytesPerElement,tt=A===o.INT||A===o.UNSIGNED_INT||St.gpuType===Fp;if(St.isInterleavedBufferAttribute){const at=St.data,Mt=at.stride,Ct=St.offset;if(at.isInstancedInterleavedBuffer){for(let Ut=0;Ut<j.locationSize;Ut++)x(j.location+Ut,at.meshPerAttribute);w.isInstancedMesh!==!0&&ct._maxInstanceCount===void 0&&(ct._maxInstanceCount=at.meshPerAttribute*at.count)}else for(let Ut=0;Ut<j.locationSize;Ut++)y(j.location+Ut);o.bindBuffer(o.ARRAY_BUFFER,Dt);for(let Ut=0;Ut<j.locationSize;Ut++)P(j.location+Ut,Gt/j.locationSize,A,yt,Mt*H,(Ct+Gt/j.locationSize*Ut)*H,tt)}else{if(St.isInstancedBufferAttribute){for(let at=0;at<j.locationSize;at++)x(j.location+at,St.meshPerAttribute);w.isInstancedMesh!==!0&&ct._maxInstanceCount===void 0&&(ct._maxInstanceCount=St.meshPerAttribute*St.count)}else for(let at=0;at<j.locationSize;at++)y(j.location+at);o.bindBuffer(o.ARRAY_BUFFER,Dt);for(let at=0;at<j.locationSize;at++)P(j.location+at,Gt/j.locationSize,A,yt,Gt*H,Gt/j.locationSize*at*H,tt)}}else if(q!==void 0){const yt=q[it];if(yt!==void 0)switch(yt.length){case 2:o.vertexAttrib2fv(j.location,yt);break;case 3:o.vertexAttrib3fv(j.location,yt);break;case 4:o.vertexAttrib4fv(j.location,yt);break;default:o.vertexAttrib1fv(j.location,yt)}}}}z()}function nt(){F();for(const w in s){const B=s[w];for(const ut in B){const ct=B[ut];for(const gt in ct)v(ct[gt].object),delete ct[gt];delete B[ut]}delete s[w]}}function G(w){if(s[w.id]===void 0)return;const B=s[w.id];for(const ut in B){const ct=B[ut];for(const gt in ct)v(ct[gt].object),delete ct[gt];delete B[ut]}delete s[w.id]}function O(w){for(const B in s){const ut=s[B];if(ut[w.id]===void 0)continue;const ct=ut[w.id];for(const gt in ct)v(ct[gt].object),delete ct[gt];delete ut[w.id]}}function F(){D(),h=!0,f!==l&&(f=l,_(f.object))}function D(){l.geometry=null,l.program=null,l.wireframe=!1}return{setup:d,reset:F,resetDefaultState:D,dispose:nt,releaseStatesOfGeometry:G,releaseStatesOfProgram:O,initAttributes:C,enableAttribute:y,disableUnusedAttributes:z}}function kA(o,e,i){let s;function l(_){s=_}function f(_,v){o.drawArrays(s,_,v),i.update(v,s,1)}function h(_,v,g){g!==0&&(o.drawArraysInstanced(s,_,v,g),i.update(v,s,g))}function d(_,v,g){if(g===0)return;e.get("WEBGL_multi_draw").multiDrawArraysWEBGL(s,_,0,v,0,g);let M=0;for(let b=0;b<g;b++)M+=v[b];i.update(M,s,1)}function p(_,v,g,S){if(g===0)return;const M=e.get("WEBGL_multi_draw");if(M===null)for(let b=0;b<_.length;b++)h(_[b],v[b],S[b]);else{M.multiDrawArraysInstancedWEBGL(s,_,0,v,0,S,0,g);let b=0;for(let C=0;C<g;C++)b+=v[C]*S[C];i.update(b,s,1)}}this.setMode=l,this.render=f,this.renderInstances=h,this.renderMultiDraw=d,this.renderMultiDrawInstances=p}function XA(o,e,i,s){let l;function f(){if(l!==void 0)return l;if(e.has("EXT_texture_filter_anisotropic")===!0){const O=e.get("EXT_texture_filter_anisotropic");l=o.getParameter(O.MAX_TEXTURE_MAX_ANISOTROPY_EXT)}else l=0;return l}function h(O){return!(O!==Ni&&s.convert(O)!==o.getParameter(o.IMPLEMENTATION_COLOR_READ_FORMAT))}function d(O){const F=O===ml&&(e.has("EXT_color_buffer_half_float")||e.has("EXT_color_buffer_float"));return!(O!==Ta&&s.convert(O)!==o.getParameter(o.IMPLEMENTATION_COLOR_READ_TYPE)&&O!==Sa&&!F)}function p(O){if(O==="highp"){if(o.getShaderPrecisionFormat(o.VERTEX_SHADER,o.HIGH_FLOAT).precision>0&&o.getShaderPrecisionFormat(o.FRAGMENT_SHADER,o.HIGH_FLOAT).precision>0)return"highp";O="mediump"}return O==="mediump"&&o.getShaderPrecisionFormat(o.VERTEX_SHADER,o.MEDIUM_FLOAT).precision>0&&o.getShaderPrecisionFormat(o.FRAGMENT_SHADER,o.MEDIUM_FLOAT).precision>0?"mediump":"lowp"}let _=i.precision!==void 0?i.precision:"highp";const v=p(_);v!==_&&(console.warn("THREE.WebGLRenderer:",_,"not supported, using",v,"instead."),_=v);const g=i.logarithmicDepthBuffer===!0,S=i.reverseDepthBuffer===!0&&e.has("EXT_clip_control"),M=o.getParameter(o.MAX_TEXTURE_IMAGE_UNITS),b=o.getParameter(o.MAX_VERTEX_TEXTURE_IMAGE_UNITS),C=o.getParameter(o.MAX_TEXTURE_SIZE),y=o.getParameter(o.MAX_CUBE_MAP_TEXTURE_SIZE),x=o.getParameter(o.MAX_VERTEX_ATTRIBS),z=o.getParameter(o.MAX_VERTEX_UNIFORM_VECTORS),P=o.getParameter(o.MAX_VARYING_VECTORS),U=o.getParameter(o.MAX_FRAGMENT_UNIFORM_VECTORS),nt=b>0,G=o.getParameter(o.MAX_SAMPLES);return{isWebGL2:!0,getMaxAnisotropy:f,getMaxPrecision:p,textureFormatReadable:h,textureTypeReadable:d,precision:_,logarithmicDepthBuffer:g,reverseDepthBuffer:S,maxTextures:M,maxVertexTextures:b,maxTextureSize:C,maxCubemapSize:y,maxAttributes:x,maxVertexUniforms:z,maxVaryings:P,maxFragmentUniforms:U,vertexTextures:nt,maxSamples:G}}function qA(o){const e=this;let i=null,s=0,l=!1,f=!1;const h=new or,d=new fe,p={value:null,needsUpdate:!1};this.uniform=p,this.numPlanes=0,this.numIntersection=0,this.init=function(g,S){const M=g.length!==0||S||s!==0||l;return l=S,s=g.length,M},this.beginShadows=function(){f=!0,v(null)},this.endShadows=function(){f=!1},this.setGlobalState=function(g,S){i=v(g,S,0)},this.setState=function(g,S,M){const b=g.clippingPlanes,C=g.clipIntersection,y=g.clipShadows,x=o.get(g);if(!l||b===null||b.length===0||f&&!y)f?v(null):_();else{const z=f?0:s,P=z*4;let U=x.clippingState||null;p.value=U,U=v(b,S,P,M);for(let nt=0;nt!==P;++nt)U[nt]=i[nt];x.clippingState=U,this.numIntersection=C?this.numPlanes:0,this.numPlanes+=z}};function _(){p.value!==i&&(p.value=i,p.needsUpdate=s>0),e.numPlanes=s,e.numIntersection=0}function v(g,S,M,b){const C=g!==null?g.length:0;let y=null;if(C!==0){if(y=p.value,b!==!0||y===null){const x=M+C*4,z=S.matrixWorldInverse;d.getNormalMatrix(z),(y===null||y.length<x)&&(y=new Float32Array(x));for(let P=0,U=M;P!==C;++P,U+=4)h.copy(g[P]).applyMatrix4(z,d),h.normal.toArray(y,U),y[U+3]=h.constant}p.value=y,p.needsUpdate=!0}return e.numPlanes=C,e.numIntersection=0,y}}function YA(o){let e=new WeakMap;function i(h,d){return d===ap?h.mapping=no:d===rp&&(h.mapping=io),h}function s(h){if(h&&h.isTexture){const d=h.mapping;if(d===ap||d===rp)if(e.has(h)){const p=e.get(h).texture;return i(p,h.mapping)}else{const p=h.image;if(p&&p.height>0){const _=new ib(p.height);return _.fromEquirectangularTexture(o,h),e.set(h,_),h.addEventListener("dispose",l),i(_.texture,h.mapping)}else return null}}return h}function l(h){const d=h.target;d.removeEventListener("dispose",l);const p=e.get(d);p!==void 0&&(e.delete(d),p.dispose())}function f(){e=new WeakMap}return{get:s,dispose:f}}class aS extends eS{constructor(e=-1,i=1,s=1,l=-1,f=.1,h=2e3){super(),this.isOrthographicCamera=!0,this.type="OrthographicCamera",this.zoom=1,this.view=null,this.left=e,this.right=i,this.top=s,this.bottom=l,this.near=f,this.far=h,this.updateProjectionMatrix()}copy(e,i){return super.copy(e,i),this.left=e.left,this.right=e.right,this.top=e.top,this.bottom=e.bottom,this.near=e.near,this.far=e.far,this.zoom=e.zoom,this.view=e.view===null?null:Object.assign({},e.view),this}setViewOffset(e,i,s,l,f,h){this.view===null&&(this.view={enabled:!0,fullWidth:1,fullHeight:1,offsetX:0,offsetY:0,width:1,height:1}),this.view.enabled=!0,this.view.fullWidth=e,this.view.fullHeight=i,this.view.offsetX=s,this.view.offsetY=l,this.view.width=f,this.view.height=h,this.updateProjectionMatrix()}clearViewOffset(){this.view!==null&&(this.view.enabled=!1),this.updateProjectionMatrix()}updateProjectionMatrix(){const e=(this.right-this.left)/(2*this.zoom),i=(this.top-this.bottom)/(2*this.zoom),s=(this.right+this.left)/2,l=(this.top+this.bottom)/2;let f=s-e,h=s+e,d=l+i,p=l-i;if(this.view!==null&&this.view.enabled){const _=(this.right-this.left)/this.view.fullWidth/this.zoom,v=(this.top-this.bottom)/this.view.fullHeight/this.zoom;f+=_*this.view.offsetX,h=f+_*this.view.width,d-=v*this.view.offsetY,p=d-v*this.view.height}this.projectionMatrix.makeOrthographic(f,h,d,p,this.near,this.far,this.coordinateSystem),this.projectionMatrixInverse.copy(this.projectionMatrix).invert()}toJSON(e){const i=super.toJSON(e);return i.object.zoom=this.zoom,i.object.left=this.left,i.object.right=this.right,i.object.top=this.top,i.object.bottom=this.bottom,i.object.near=this.near,i.object.far=this.far,this.view!==null&&(i.object.view=Object.assign({},this.view)),i}}const Qs=4,Yv=[.125,.215,.35,.446,.526,.582],Yr=20,Fd=new aS,Wv=new Ee;let Hd=null,Gd=0,Vd=0,kd=!1;const Xr=(1+Math.sqrt(5))/2,Ks=1/Xr,jv=[new rt(-Xr,Ks,0),new rt(Xr,Ks,0),new rt(-Ks,0,Xr),new rt(Ks,0,Xr),new rt(0,Xr,-Ks),new rt(0,Xr,Ks),new rt(-1,1,-1),new rt(1,1,-1),new rt(-1,1,1),new rt(1,1,1)];class Zv{constructor(e){this._renderer=e,this._pingPongRenderTarget=null,this._lodMax=0,this._cubeSize=0,this._lodPlanes=[],this._sizeLods=[],this._sigmas=[],this._blurMaterial=null,this._cubemapMaterial=null,this._equirectMaterial=null,this._compileMaterial(this._blurMaterial)}fromScene(e,i=0,s=.1,l=100){Hd=this._renderer.getRenderTarget(),Gd=this._renderer.getActiveCubeFace(),Vd=this._renderer.getActiveMipmapLevel(),kd=this._renderer.xr.enabled,this._renderer.xr.enabled=!1,this._setSize(256);const f=this._allocateTargets();return f.depthBuffer=!0,this._sceneToCubeUV(e,s,l,f),i>0&&this._blur(f,0,0,i),this._applyPMREM(f),this._cleanup(f),f}fromEquirectangular(e,i=null){return this._fromTexture(e,i)}fromCubemap(e,i=null){return this._fromTexture(e,i)}compileCubemapShader(){this._cubemapMaterial===null&&(this._cubemapMaterial=Jv(),this._compileMaterial(this._cubemapMaterial))}compileEquirectangularShader(){this._equirectMaterial===null&&(this._equirectMaterial=Qv(),this._compileMaterial(this._equirectMaterial))}dispose(){this._dispose(),this._cubemapMaterial!==null&&this._cubemapMaterial.dispose(),this._equirectMaterial!==null&&this._equirectMaterial.dispose()}_setSize(e){this._lodMax=Math.floor(Math.log2(e)),this._cubeSize=Math.pow(2,this._lodMax)}_dispose(){this._blurMaterial!==null&&this._blurMaterial.dispose(),this._pingPongRenderTarget!==null&&this._pingPongRenderTarget.dispose();for(let e=0;e<this._lodPlanes.length;e++)this._lodPlanes[e].dispose()}_cleanup(e){this._renderer.setRenderTarget(Hd,Gd,Vd),this._renderer.xr.enabled=kd,e.scissorTest=!1,fu(e,0,0,e.width,e.height)}_fromTexture(e,i){e.mapping===no||e.mapping===io?this._setSize(e.image.length===0?16:e.image[0].width||e.image[0].image.width):this._setSize(e.image.width/4),Hd=this._renderer.getRenderTarget(),Gd=this._renderer.getActiveCubeFace(),Vd=this._renderer.getActiveMipmapLevel(),kd=this._renderer.xr.enabled,this._renderer.xr.enabled=!1;const s=i||this._allocateTargets();return this._textureToCubeUV(e,s),this._applyPMREM(s),this._cleanup(s),s}_allocateTargets(){const e=3*Math.max(this._cubeSize,112),i=4*this._cubeSize,s={magFilter:ji,minFilter:ji,generateMipmaps:!1,type:ml,format:Ni,colorSpace:oo,depthBuffer:!1},l=Kv(e,i,s);if(this._pingPongRenderTarget===null||this._pingPongRenderTarget.width!==e||this._pingPongRenderTarget.height!==i){this._pingPongRenderTarget!==null&&this._dispose(),this._pingPongRenderTarget=Kv(e,i,s);const{_lodMax:f}=this;({sizeLods:this._sizeLods,lodPlanes:this._lodPlanes,sigmas:this._sigmas}=WA(f)),this._blurMaterial=jA(f,e,i)}return l}_compileMaterial(e){const i=new Li(this._lodPlanes[0],e);this._renderer.compile(i,Fd)}_sceneToCubeUV(e,i,s,l){const d=new Si(90,1,i,s),p=[1,-1,1,1,1,1],_=[1,1,1,-1,-1,-1],v=this._renderer,g=v.autoClear,S=v.toneMapping;v.getClearColor(Wv),v.toneMapping=fr,v.autoClear=!1;const M=new Jx({name:"PMREM.Background",side:Yn,depthWrite:!1,depthTest:!1}),b=new Li(new xl,M);let C=!1;const y=e.background;y?y.isColor&&(M.color.copy(y),e.background=null,C=!0):(M.color.copy(Wv),C=!0);for(let x=0;x<6;x++){const z=x%3;z===0?(d.up.set(0,p[x],0),d.lookAt(_[x],0,0)):z===1?(d.up.set(0,0,p[x]),d.lookAt(0,_[x],0)):(d.up.set(0,p[x],0),d.lookAt(0,0,_[x]));const P=this._cubeSize;fu(l,z*P,x>2?P:0,P,P),v.setRenderTarget(l),C&&v.render(b,d),v.render(e,d)}b.geometry.dispose(),b.material.dispose(),v.toneMapping=S,v.autoClear=g,e.background=y}_textureToCubeUV(e,i){const s=this._renderer,l=e.mapping===no||e.mapping===io;l?(this._cubemapMaterial===null&&(this._cubemapMaterial=Jv()),this._cubemapMaterial.uniforms.flipEnvMap.value=e.isRenderTargetTexture===!1?-1:1):this._equirectMaterial===null&&(this._equirectMaterial=Qv());const f=l?this._cubemapMaterial:this._equirectMaterial,h=new Li(this._lodPlanes[0],f),d=f.uniforms;d.envMap.value=e;const p=this._cubeSize;fu(i,0,0,3*p,2*p),s.setRenderTarget(i),s.render(h,Fd)}_applyPMREM(e){const i=this._renderer,s=i.autoClear;i.autoClear=!1;const l=this._lodPlanes.length;for(let f=1;f<l;f++){const h=Math.sqrt(this._sigmas[f]*this._sigmas[f]-this._sigmas[f-1]*this._sigmas[f-1]),d=jv[(l-f-1)%jv.length];this._blur(e,f-1,f,h,d)}i.autoClear=s}_blur(e,i,s,l,f){const h=this._pingPongRenderTarget;this._halfBlur(e,h,i,s,l,"latitudinal",f),this._halfBlur(h,e,s,s,l,"longitudinal",f)}_halfBlur(e,i,s,l,f,h,d){const p=this._renderer,_=this._blurMaterial;h!=="latitudinal"&&h!=="longitudinal"&&console.error("blur direction must be either latitudinal or longitudinal!");const v=3,g=new Li(this._lodPlanes[l],_),S=_.uniforms,M=this._sizeLods[s]-1,b=isFinite(f)?Math.PI/(2*M):2*Math.PI/(2*Yr-1),C=f/b,y=isFinite(f)?1+Math.floor(v*C):Yr;y>Yr&&console.warn(`sigmaRadians, ${f}, is too large and will clip, as it requested ${y} samples when the maximum is set to ${Yr}`);const x=[];let z=0;for(let O=0;O<Yr;++O){const F=O/C,D=Math.exp(-F*F/2);x.push(D),O===0?z+=D:O<y&&(z+=2*D)}for(let O=0;O<x.length;O++)x[O]=x[O]/z;S.envMap.value=e.texture,S.samples.value=y,S.weights.value=x,S.latitudinal.value=h==="latitudinal",d&&(S.poleAxis.value=d);const{_lodMax:P}=this;S.dTheta.value=b,S.mipInt.value=P-s;const U=this._sizeLods[l],nt=3*U*(l>P-Qs?l-P+Qs:0),G=4*(this._cubeSize-U);fu(i,nt,G,3*U,2*U),p.setRenderTarget(i),p.render(g,Fd)}}function WA(o){const e=[],i=[],s=[];let l=o;const f=o-Qs+1+Yv.length;for(let h=0;h<f;h++){const d=Math.pow(2,l);i.push(d);let p=1/d;h>o-Qs?p=Yv[h-o+Qs-1]:h===0&&(p=0),s.push(p);const _=1/(d-2),v=-_,g=1+_,S=[v,v,g,v,g,g,v,v,g,g,v,g],M=6,b=6,C=3,y=2,x=1,z=new Float32Array(C*b*M),P=new Float32Array(y*b*M),U=new Float32Array(x*b*M);for(let G=0;G<M;G++){const O=G%3*2/3-1,F=G>2?0:-1,D=[O,F,0,O+2/3,F,0,O+2/3,F+1,0,O,F,0,O+2/3,F+1,0,O,F+1,0];z.set(D,C*b*G),P.set(S,y*b*G);const w=[G,G,G,G,G,G];U.set(w,x*b*G)}const nt=new yi;nt.setAttribute("position",new oi(z,C)),nt.setAttribute("uv",new oi(P,y)),nt.setAttribute("faceIndex",new oi(U,x)),e.push(nt),l>Qs&&l--}return{lodPlanes:e,sizeLods:i,sigmas:s}}function Kv(o,e,i){const s=new Kr(o,e,i);return s.texture.mapping=Ru,s.texture.name="PMREM.cubeUv",s.scissorTest=!0,s}function fu(o,e,i,s,l){o.viewport.set(e,i,s,l),o.scissor.set(e,i,s,l)}function jA(o,e,i){const s=new Float32Array(Yr),l=new rt(0,1,0);return new dr({name:"SphericalGaussianBlur",defines:{n:Yr,CUBEUV_TEXEL_WIDTH:1/e,CUBEUV_TEXEL_HEIGHT:1/i,CUBEUV_MAX_MIP:`${o}.0`},uniforms:{envMap:{value:null},samples:{value:1},weights:{value:s},latitudinal:{value:!1},dTheta:{value:0},mipInt:{value:0},poleAxis:{value:l}},vertexShader:Zp(),fragmentShader:`

			precision mediump float;
			precision mediump int;

			varying vec3 vOutputDirection;

			uniform sampler2D envMap;
			uniform int samples;
			uniform float weights[ n ];
			uniform bool latitudinal;
			uniform float dTheta;
			uniform float mipInt;
			uniform vec3 poleAxis;

			#define ENVMAP_TYPE_CUBE_UV
			#include <cube_uv_reflection_fragment>

			vec3 getSample( float theta, vec3 axis ) {

				float cosTheta = cos( theta );
				// Rodrigues' axis-angle rotation
				vec3 sampleDirection = vOutputDirection * cosTheta
					+ cross( axis, vOutputDirection ) * sin( theta )
					+ axis * dot( axis, vOutputDirection ) * ( 1.0 - cosTheta );

				return bilinearCubeUV( envMap, sampleDirection, mipInt );

			}

			void main() {

				vec3 axis = latitudinal ? poleAxis : cross( poleAxis, vOutputDirection );

				if ( all( equal( axis, vec3( 0.0 ) ) ) ) {

					axis = vec3( vOutputDirection.z, 0.0, - vOutputDirection.x );

				}

				axis = normalize( axis );

				gl_FragColor = vec4( 0.0, 0.0, 0.0, 1.0 );
				gl_FragColor.rgb += weights[ 0 ] * getSample( 0.0, axis );

				for ( int i = 1; i < n; i++ ) {

					if ( i >= samples ) {

						break;

					}

					float theta = dTheta * float( i );
					gl_FragColor.rgb += weights[ i ] * getSample( -1.0 * theta, axis );
					gl_FragColor.rgb += weights[ i ] * getSample( theta, axis );

				}

			}
		`,blending:ur,depthTest:!1,depthWrite:!1})}function Qv(){return new dr({name:"EquirectangularToCubeUV",uniforms:{envMap:{value:null}},vertexShader:Zp(),fragmentShader:`

			precision mediump float;
			precision mediump int;

			varying vec3 vOutputDirection;

			uniform sampler2D envMap;

			#include <common>

			void main() {

				vec3 outputDirection = normalize( vOutputDirection );
				vec2 uv = equirectUv( outputDirection );

				gl_FragColor = vec4( texture2D ( envMap, uv ).rgb, 1.0 );

			}
		`,blending:ur,depthTest:!1,depthWrite:!1})}function Jv(){return new dr({name:"CubemapToCubeUV",uniforms:{envMap:{value:null},flipEnvMap:{value:-1}},vertexShader:Zp(),fragmentShader:`

			precision mediump float;
			precision mediump int;

			uniform float flipEnvMap;

			varying vec3 vOutputDirection;

			uniform samplerCube envMap;

			void main() {

				gl_FragColor = textureCube( envMap, vec3( flipEnvMap * vOutputDirection.x, vOutputDirection.yz ) );

			}
		`,blending:ur,depthTest:!1,depthWrite:!1})}function Zp(){return`

		precision mediump float;
		precision mediump int;

		attribute float faceIndex;

		varying vec3 vOutputDirection;

		// RH coordinate system; PMREM face-indexing convention
		vec3 getDirection( vec2 uv, float face ) {

			uv = 2.0 * uv - 1.0;

			vec3 direction = vec3( uv, 1.0 );

			if ( face == 0.0 ) {

				direction = direction.zyx; // ( 1, v, u ) pos x

			} else if ( face == 1.0 ) {

				direction = direction.xzy;
				direction.xz *= -1.0; // ( -u, 1, -v ) pos y

			} else if ( face == 2.0 ) {

				direction.x *= -1.0; // ( -u, v, 1 ) pos z

			} else if ( face == 3.0 ) {

				direction = direction.zyx;
				direction.xz *= -1.0; // ( -1, v, -u ) neg x

			} else if ( face == 4.0 ) {

				direction = direction.xzy;
				direction.xy *= -1.0; // ( -u, -1, v ) neg y

			} else if ( face == 5.0 ) {

				direction.z *= -1.0; // ( u, v, -1 ) neg z

			}

			return direction;

		}

		void main() {

			vOutputDirection = getDirection( uv, faceIndex );
			gl_Position = vec4( position, 1.0 );

		}
	`}function ZA(o){let e=new WeakMap,i=null;function s(d){if(d&&d.isTexture){const p=d.mapping,_=p===ap||p===rp,v=p===no||p===io;if(_||v){let g=e.get(d);const S=g!==void 0?g.texture.pmremVersion:0;if(d.isRenderTargetTexture&&d.pmremVersion!==S)return i===null&&(i=new Zv(o)),g=_?i.fromEquirectangular(d,g):i.fromCubemap(d,g),g.texture.pmremVersion=d.pmremVersion,e.set(d,g),g.texture;if(g!==void 0)return g.texture;{const M=d.image;return _&&M&&M.height>0||v&&M&&l(M)?(i===null&&(i=new Zv(o)),g=_?i.fromEquirectangular(d):i.fromCubemap(d),g.texture.pmremVersion=d.pmremVersion,e.set(d,g),d.addEventListener("dispose",f),g.texture):null}}}return d}function l(d){let p=0;const _=6;for(let v=0;v<_;v++)d[v]!==void 0&&p++;return p===_}function f(d){const p=d.target;p.removeEventListener("dispose",f);const _=e.get(p);_!==void 0&&(e.delete(p),_.dispose())}function h(){e=new WeakMap,i!==null&&(i.dispose(),i=null)}return{get:s,dispose:h}}function KA(o){const e={};function i(s){if(e[s]!==void 0)return e[s];let l;switch(s){case"WEBGL_depth_texture":l=o.getExtension("WEBGL_depth_texture")||o.getExtension("MOZ_WEBGL_depth_texture")||o.getExtension("WEBKIT_WEBGL_depth_texture");break;case"EXT_texture_filter_anisotropic":l=o.getExtension("EXT_texture_filter_anisotropic")||o.getExtension("MOZ_EXT_texture_filter_anisotropic")||o.getExtension("WEBKIT_EXT_texture_filter_anisotropic");break;case"WEBGL_compressed_texture_s3tc":l=o.getExtension("WEBGL_compressed_texture_s3tc")||o.getExtension("MOZ_WEBGL_compressed_texture_s3tc")||o.getExtension("WEBKIT_WEBGL_compressed_texture_s3tc");break;case"WEBGL_compressed_texture_pvrtc":l=o.getExtension("WEBGL_compressed_texture_pvrtc")||o.getExtension("WEBKIT_WEBGL_compressed_texture_pvrtc");break;default:l=o.getExtension(s)}return e[s]=l,l}return{has:function(s){return i(s)!==null},init:function(){i("EXT_color_buffer_float"),i("WEBGL_clip_cull_distance"),i("OES_texture_float_linear"),i("EXT_color_buffer_half_float"),i("WEBGL_multisampled_render_to_texture"),i("WEBGL_render_shared_exponent")},get:function(s){const l=i(s);return l===null&&hl("THREE.WebGLRenderer: "+s+" extension not supported."),l}}}function QA(o,e,i,s){const l={},f=new WeakMap;function h(g){const S=g.target;S.index!==null&&e.remove(S.index);for(const b in S.attributes)e.remove(S.attributes[b]);for(const b in S.morphAttributes){const C=S.morphAttributes[b];for(let y=0,x=C.length;y<x;y++)e.remove(C[y])}S.removeEventListener("dispose",h),delete l[S.id];const M=f.get(S);M&&(e.remove(M),f.delete(S)),s.releaseStatesOfGeometry(S),S.isInstancedBufferGeometry===!0&&delete S._maxInstanceCount,i.memory.geometries--}function d(g,S){return l[S.id]===!0||(S.addEventListener("dispose",h),l[S.id]=!0,i.memory.geometries++),S}function p(g){const S=g.attributes;for(const b in S)e.update(S[b],o.ARRAY_BUFFER);const M=g.morphAttributes;for(const b in M){const C=M[b];for(let y=0,x=C.length;y<x;y++)e.update(C[y],o.ARRAY_BUFFER)}}function _(g){const S=[],M=g.index,b=g.attributes.position;let C=0;if(M!==null){const z=M.array;C=M.version;for(let P=0,U=z.length;P<U;P+=3){const nt=z[P+0],G=z[P+1],O=z[P+2];S.push(nt,G,G,O,O,nt)}}else if(b!==void 0){const z=b.array;C=b.version;for(let P=0,U=z.length/3-1;P<U;P+=3){const nt=P+0,G=P+1,O=P+2;S.push(nt,G,G,O,O,nt)}}else return;const y=new(jx(S)?Wp:$x)(S,1);y.version=C;const x=f.get(g);x&&e.remove(x),f.set(g,y)}function v(g){const S=f.get(g);if(S){const M=g.index;M!==null&&S.version<M.version&&_(g)}else _(g);return f.get(g)}return{get:d,update:p,getWireframeAttribute:v}}function JA(o,e,i){let s;function l(S){s=S}let f,h;function d(S){f=S.type,h=S.bytesPerElement}function p(S,M){o.drawElements(s,M,f,S*h),i.update(M,s,1)}function _(S,M,b){b!==0&&(o.drawElementsInstanced(s,M,f,S*h,b),i.update(M,s,b))}function v(S,M,b){if(b===0)return;e.get("WEBGL_multi_draw").multiDrawElementsWEBGL(s,M,0,f,S,0,b);let y=0;for(let x=0;x<b;x++)y+=M[x];i.update(y,s,1)}function g(S,M,b,C){if(b===0)return;const y=e.get("WEBGL_multi_draw");if(y===null)for(let x=0;x<S.length;x++)_(S[x]/h,M[x],C[x]);else{y.multiDrawElementsInstancedWEBGL(s,M,0,f,S,0,C,0,b);let x=0;for(let z=0;z<b;z++)x+=M[z]*C[z];i.update(x,s,1)}}this.setMode=l,this.setIndex=d,this.render=p,this.renderInstances=_,this.renderMultiDraw=v,this.renderMultiDrawInstances=g}function $A(o){const e={geometries:0,textures:0},i={frame:0,calls:0,triangles:0,points:0,lines:0};function s(f,h,d){switch(i.calls++,h){case o.TRIANGLES:i.triangles+=d*(f/3);break;case o.LINES:i.lines+=d*(f/2);break;case o.LINE_STRIP:i.lines+=d*(f-1);break;case o.LINE_LOOP:i.lines+=d*f;break;case o.POINTS:i.points+=d*f;break;default:console.error("THREE.WebGLInfo: Unknown draw mode:",h);break}}function l(){i.calls=0,i.triangles=0,i.points=0,i.lines=0}return{memory:e,render:i,programs:null,autoReset:!0,reset:l,update:s}}function tR(o,e,i){const s=new WeakMap,l=new Je;function f(h,d,p){const _=h.morphTargetInfluences,v=d.morphAttributes.position||d.morphAttributes.normal||d.morphAttributes.color,g=v!==void 0?v.length:0;let S=s.get(d);if(S===void 0||S.count!==g){let w=function(){F.dispose(),s.delete(d),d.removeEventListener("dispose",w)};var M=w;S!==void 0&&S.texture.dispose();const b=d.morphAttributes.position!==void 0,C=d.morphAttributes.normal!==void 0,y=d.morphAttributes.color!==void 0,x=d.morphAttributes.position||[],z=d.morphAttributes.normal||[],P=d.morphAttributes.color||[];let U=0;b===!0&&(U=1),C===!0&&(U=2),y===!0&&(U=3);let nt=d.attributes.position.count*U,G=1;nt>e.maxTextureSize&&(G=Math.ceil(nt/e.maxTextureSize),nt=e.maxTextureSize);const O=new Float32Array(nt*G*4*g),F=new Kx(O,nt,G,g);F.type=Sa,F.needsUpdate=!0;const D=U*4;for(let B=0;B<g;B++){const ut=x[B],ct=z[B],gt=P[B],st=nt*G*4*B;for(let q=0;q<ut.count;q++){const it=q*D;b===!0&&(l.fromBufferAttribute(ut,q),O[st+it+0]=l.x,O[st+it+1]=l.y,O[st+it+2]=l.z,O[st+it+3]=0),C===!0&&(l.fromBufferAttribute(ct,q),O[st+it+4]=l.x,O[st+it+5]=l.y,O[st+it+6]=l.z,O[st+it+7]=0),y===!0&&(l.fromBufferAttribute(gt,q),O[st+it+8]=l.x,O[st+it+9]=l.y,O[st+it+10]=l.z,O[st+it+11]=gt.itemSize===4?l.w:1)}}S={count:g,texture:F,size:new Ue(nt,G)},s.set(d,S),d.addEventListener("dispose",w)}if(h.isInstancedMesh===!0&&h.morphTexture!==null)p.getUniforms().setValue(o,"morphTexture",h.morphTexture,i);else{let b=0;for(let y=0;y<_.length;y++)b+=_[y];const C=d.morphTargetsRelative?1:1-b;p.getUniforms().setValue(o,"morphTargetBaseInfluence",C),p.getUniforms().setValue(o,"morphTargetInfluences",_)}p.getUniforms().setValue(o,"morphTargetsTexture",S.texture,i),p.getUniforms().setValue(o,"morphTargetsTextureSize",S.size)}return{update:f}}function eR(o,e,i,s){let l=new WeakMap;function f(p){const _=s.render.frame,v=p.geometry,g=e.get(p,v);if(l.get(g)!==_&&(e.update(g),l.set(g,_)),p.isInstancedMesh&&(p.hasEventListener("dispose",d)===!1&&p.addEventListener("dispose",d),l.get(p)!==_&&(i.update(p.instanceMatrix,o.ARRAY_BUFFER),p.instanceColor!==null&&i.update(p.instanceColor,o.ARRAY_BUFFER),l.set(p,_))),p.isSkinnedMesh){const S=p.skeleton;l.get(S)!==_&&(S.update(),l.set(S,_))}return g}function h(){l=new WeakMap}function d(p){const _=p.target;_.removeEventListener("dispose",d),i.remove(_.instanceMatrix),_.instanceColor!==null&&i.remove(_.instanceColor)}return{update:f,dispose:h}}class rS extends Wn{constructor(e,i,s,l,f,h,d,p,_,v=$s){if(v!==$s&&v!==ro)throw new Error("DepthTexture format must be either THREE.DepthFormat or THREE.DepthStencilFormat");s===void 0&&v===$s&&(s=Zr),s===void 0&&v===ro&&(s=ao),super(null,l,f,h,d,p,v,s,_),this.isDepthTexture=!0,this.image={width:e,height:i},this.magFilter=d!==void 0?d:Oi,this.minFilter=p!==void 0?p:Oi,this.flipY=!1,this.generateMipmaps=!1,this.compareFunction=null}copy(e){return super.copy(e),this.compareFunction=e.compareFunction,this}toJSON(e){const i=super.toJSON(e);return this.compareFunction!==null&&(i.compareFunction=this.compareFunction),i}}const sS=new Wn,$v=new rS(1,1),oS=new Kx,lS=new GT,cS=new nS,tx=[],ex=[],nx=new Float32Array(16),ix=new Float32Array(9),ax=new Float32Array(4);function uo(o,e,i){const s=o[0];if(s<=0||s>0)return o;const l=e*i;let f=tx[l];if(f===void 0&&(f=new Float32Array(l),tx[l]=f),e!==0){s.toArray(f,0);for(let h=1,d=0;h!==e;++h)d+=i,o[h].toArray(f,d)}return f}function un(o,e){if(o.length!==e.length)return!1;for(let i=0,s=o.length;i<s;i++)if(o[i]!==e[i])return!1;return!0}function fn(o,e){for(let i=0,s=e.length;i<s;i++)o[i]=e[i]}function Uu(o,e){let i=ex[e];i===void 0&&(i=new Int32Array(e),ex[e]=i);for(let s=0;s!==e;++s)i[s]=o.allocateTextureUnit();return i}function nR(o,e){const i=this.cache;i[0]!==e&&(o.uniform1f(this.addr,e),i[0]=e)}function iR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y)&&(o.uniform2f(this.addr,e.x,e.y),i[0]=e.x,i[1]=e.y);else{if(un(i,e))return;o.uniform2fv(this.addr,e),fn(i,e)}}function aR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y||i[2]!==e.z)&&(o.uniform3f(this.addr,e.x,e.y,e.z),i[0]=e.x,i[1]=e.y,i[2]=e.z);else if(e.r!==void 0)(i[0]!==e.r||i[1]!==e.g||i[2]!==e.b)&&(o.uniform3f(this.addr,e.r,e.g,e.b),i[0]=e.r,i[1]=e.g,i[2]=e.b);else{if(un(i,e))return;o.uniform3fv(this.addr,e),fn(i,e)}}function rR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y||i[2]!==e.z||i[3]!==e.w)&&(o.uniform4f(this.addr,e.x,e.y,e.z,e.w),i[0]=e.x,i[1]=e.y,i[2]=e.z,i[3]=e.w);else{if(un(i,e))return;o.uniform4fv(this.addr,e),fn(i,e)}}function sR(o,e){const i=this.cache,s=e.elements;if(s===void 0){if(un(i,e))return;o.uniformMatrix2fv(this.addr,!1,e),fn(i,e)}else{if(un(i,s))return;ax.set(s),o.uniformMatrix2fv(this.addr,!1,ax),fn(i,s)}}function oR(o,e){const i=this.cache,s=e.elements;if(s===void 0){if(un(i,e))return;o.uniformMatrix3fv(this.addr,!1,e),fn(i,e)}else{if(un(i,s))return;ix.set(s),o.uniformMatrix3fv(this.addr,!1,ix),fn(i,s)}}function lR(o,e){const i=this.cache,s=e.elements;if(s===void 0){if(un(i,e))return;o.uniformMatrix4fv(this.addr,!1,e),fn(i,e)}else{if(un(i,s))return;nx.set(s),o.uniformMatrix4fv(this.addr,!1,nx),fn(i,s)}}function cR(o,e){const i=this.cache;i[0]!==e&&(o.uniform1i(this.addr,e),i[0]=e)}function uR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y)&&(o.uniform2i(this.addr,e.x,e.y),i[0]=e.x,i[1]=e.y);else{if(un(i,e))return;o.uniform2iv(this.addr,e),fn(i,e)}}function fR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y||i[2]!==e.z)&&(o.uniform3i(this.addr,e.x,e.y,e.z),i[0]=e.x,i[1]=e.y,i[2]=e.z);else{if(un(i,e))return;o.uniform3iv(this.addr,e),fn(i,e)}}function hR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y||i[2]!==e.z||i[3]!==e.w)&&(o.uniform4i(this.addr,e.x,e.y,e.z,e.w),i[0]=e.x,i[1]=e.y,i[2]=e.z,i[3]=e.w);else{if(un(i,e))return;o.uniform4iv(this.addr,e),fn(i,e)}}function dR(o,e){const i=this.cache;i[0]!==e&&(o.uniform1ui(this.addr,e),i[0]=e)}function pR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y)&&(o.uniform2ui(this.addr,e.x,e.y),i[0]=e.x,i[1]=e.y);else{if(un(i,e))return;o.uniform2uiv(this.addr,e),fn(i,e)}}function mR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y||i[2]!==e.z)&&(o.uniform3ui(this.addr,e.x,e.y,e.z),i[0]=e.x,i[1]=e.y,i[2]=e.z);else{if(un(i,e))return;o.uniform3uiv(this.addr,e),fn(i,e)}}function gR(o,e){const i=this.cache;if(e.x!==void 0)(i[0]!==e.x||i[1]!==e.y||i[2]!==e.z||i[3]!==e.w)&&(o.uniform4ui(this.addr,e.x,e.y,e.z,e.w),i[0]=e.x,i[1]=e.y,i[2]=e.z,i[3]=e.w);else{if(un(i,e))return;o.uniform4uiv(this.addr,e),fn(i,e)}}function _R(o,e,i){const s=this.cache,l=i.allocateTextureUnit();s[0]!==l&&(o.uniform1i(this.addr,l),s[0]=l);let f;this.type===o.SAMPLER_2D_SHADOW?($v.compareFunction=Wx,f=$v):f=sS,i.setTexture2D(e||f,l)}function vR(o,e,i){const s=this.cache,l=i.allocateTextureUnit();s[0]!==l&&(o.uniform1i(this.addr,l),s[0]=l),i.setTexture3D(e||lS,l)}function xR(o,e,i){const s=this.cache,l=i.allocateTextureUnit();s[0]!==l&&(o.uniform1i(this.addr,l),s[0]=l),i.setTextureCube(e||cS,l)}function SR(o,e,i){const s=this.cache,l=i.allocateTextureUnit();s[0]!==l&&(o.uniform1i(this.addr,l),s[0]=l),i.setTexture2DArray(e||oS,l)}function yR(o){switch(o){case 5126:return nR;case 35664:return iR;case 35665:return aR;case 35666:return rR;case 35674:return sR;case 35675:return oR;case 35676:return lR;case 5124:case 35670:return cR;case 35667:case 35671:return uR;case 35668:case 35672:return fR;case 35669:case 35673:return hR;case 5125:return dR;case 36294:return pR;case 36295:return mR;case 36296:return gR;case 35678:case 36198:case 36298:case 36306:case 35682:return _R;case 35679:case 36299:case 36307:return vR;case 35680:case 36300:case 36308:case 36293:return xR;case 36289:case 36303:case 36311:case 36292:return SR}}function MR(o,e){o.uniform1fv(this.addr,e)}function ER(o,e){const i=uo(e,this.size,2);o.uniform2fv(this.addr,i)}function TR(o,e){const i=uo(e,this.size,3);o.uniform3fv(this.addr,i)}function bR(o,e){const i=uo(e,this.size,4);o.uniform4fv(this.addr,i)}function AR(o,e){const i=uo(e,this.size,4);o.uniformMatrix2fv(this.addr,!1,i)}function RR(o,e){const i=uo(e,this.size,9);o.uniformMatrix3fv(this.addr,!1,i)}function CR(o,e){const i=uo(e,this.size,16);o.uniformMatrix4fv(this.addr,!1,i)}function wR(o,e){o.uniform1iv(this.addr,e)}function DR(o,e){o.uniform2iv(this.addr,e)}function UR(o,e){o.uniform3iv(this.addr,e)}function NR(o,e){o.uniform4iv(this.addr,e)}function LR(o,e){o.uniform1uiv(this.addr,e)}function OR(o,e){o.uniform2uiv(this.addr,e)}function PR(o,e){o.uniform3uiv(this.addr,e)}function zR(o,e){o.uniform4uiv(this.addr,e)}function IR(o,e,i){const s=this.cache,l=e.length,f=Uu(i,l);un(s,f)||(o.uniform1iv(this.addr,f),fn(s,f));for(let h=0;h!==l;++h)i.setTexture2D(e[h]||sS,f[h])}function BR(o,e,i){const s=this.cache,l=e.length,f=Uu(i,l);un(s,f)||(o.uniform1iv(this.addr,f),fn(s,f));for(let h=0;h!==l;++h)i.setTexture3D(e[h]||lS,f[h])}function FR(o,e,i){const s=this.cache,l=e.length,f=Uu(i,l);un(s,f)||(o.uniform1iv(this.addr,f),fn(s,f));for(let h=0;h!==l;++h)i.setTextureCube(e[h]||cS,f[h])}function HR(o,e,i){const s=this.cache,l=e.length,f=Uu(i,l);un(s,f)||(o.uniform1iv(this.addr,f),fn(s,f));for(let h=0;h!==l;++h)i.setTexture2DArray(e[h]||oS,f[h])}function GR(o){switch(o){case 5126:return MR;case 35664:return ER;case 35665:return TR;case 35666:return bR;case 35674:return AR;case 35675:return RR;case 35676:return CR;case 5124:case 35670:return wR;case 35667:case 35671:return DR;case 35668:case 35672:return UR;case 35669:case 35673:return NR;case 5125:return LR;case 36294:return OR;case 36295:return PR;case 36296:return zR;case 35678:case 36198:case 36298:case 36306:case 35682:return IR;case 35679:case 36299:case 36307:return BR;case 35680:case 36300:case 36308:case 36293:return FR;case 36289:case 36303:case 36311:case 36292:return HR}}class VR{constructor(e,i,s){this.id=e,this.addr=s,this.cache=[],this.type=i.type,this.setValue=yR(i.type)}}class kR{constructor(e,i,s){this.id=e,this.addr=s,this.cache=[],this.type=i.type,this.size=i.size,this.setValue=GR(i.type)}}class XR{constructor(e){this.id=e,this.seq=[],this.map={}}setValue(e,i,s){const l=this.seq;for(let f=0,h=l.length;f!==h;++f){const d=l[f];d.setValue(e,i[d.id],s)}}}const Xd=/(\w+)(\])?(\[|\.)?/g;function rx(o,e){o.seq.push(e),o.map[e.id]=e}function qR(o,e,i){const s=o.name,l=s.length;for(Xd.lastIndex=0;;){const f=Xd.exec(s),h=Xd.lastIndex;let d=f[1];const p=f[2]==="]",_=f[3];if(p&&(d=d|0),_===void 0||_==="["&&h+2===l){rx(i,_===void 0?new VR(d,o,e):new kR(d,o,e));break}else{let g=i.map[d];g===void 0&&(g=new XR(d),rx(i,g)),i=g}}}class Mu{constructor(e,i){this.seq=[],this.map={};const s=e.getProgramParameter(i,e.ACTIVE_UNIFORMS);for(let l=0;l<s;++l){const f=e.getActiveUniform(i,l),h=e.getUniformLocation(i,f.name);qR(f,h,this)}}setValue(e,i,s,l){const f=this.map[i];f!==void 0&&f.setValue(e,s,l)}setOptional(e,i,s){const l=i[s];l!==void 0&&this.setValue(e,s,l)}static upload(e,i,s,l){for(let f=0,h=i.length;f!==h;++f){const d=i[f],p=s[d.id];p.needsUpdate!==!1&&d.setValue(e,p.value,l)}}static seqWithValue(e,i){const s=[];for(let l=0,f=e.length;l!==f;++l){const h=e[l];h.id in i&&s.push(h)}return s}}function sx(o,e,i){const s=o.createShader(e);return o.shaderSource(s,i),o.compileShader(s),s}const YR=37297;let WR=0;function jR(o,e){const i=o.split(`
`),s=[],l=Math.max(e-6,0),f=Math.min(e+6,i.length);for(let h=l;h<f;h++){const d=h+1;s.push(`${d===e?">":" "} ${d}: ${i[h]}`)}return s.join(`
`)}const ox=new fe;function ZR(o){Ce._getMatrix(ox,Ce.workingColorSpace,o);const e=`mat3( ${ox.elements.map(i=>i.toFixed(4))} )`;switch(Ce.getTransfer(o)){case Cu:return[e,"LinearTransferOETF"];case Fe:return[e,"sRGBTransferOETF"];default:return console.warn("THREE.WebGLProgram: Unsupported color space: ",o),[e,"LinearTransferOETF"]}}function lx(o,e,i){const s=o.getShaderParameter(e,o.COMPILE_STATUS),l=o.getShaderInfoLog(e).trim();if(s&&l==="")return"";const f=/ERROR: 0:(\d+)/.exec(l);if(f){const h=parseInt(f[1]);return i.toUpperCase()+`

`+l+`

`+jR(o.getShaderSource(e),h)}else return l}function KR(o,e){const i=ZR(e);return[`vec4 ${o}( vec4 value ) {`,`	return ${i[1]}( vec4( value.rgb * ${i[0]}, value.a ) );`,"}"].join(`
`)}function QR(o,e){let i;switch(e){case pT:i="Linear";break;case mT:i="Reinhard";break;case gT:i="Cineon";break;case _T:i="ACESFilmic";break;case xT:i="AgX";break;case ST:i="Neutral";break;case vT:i="Custom";break;default:console.warn("THREE.WebGLProgram: Unsupported toneMapping:",e),i="Linear"}return"vec3 "+o+"( vec3 color ) { return "+i+"ToneMapping( color ); }"}const hu=new rt;function JR(){Ce.getLuminanceCoefficients(hu);const o=hu.x.toFixed(4),e=hu.y.toFixed(4),i=hu.z.toFixed(4);return["float luminance( const in vec3 rgb ) {",`	const vec3 weights = vec3( ${o}, ${e}, ${i} );`,"	return dot( weights, rgb );","}"].join(`
`)}function $R(o){return[o.extensionClipCullDistance?"#extension GL_ANGLE_clip_cull_distance : require":"",o.extensionMultiDraw?"#extension GL_ANGLE_multi_draw : require":""].filter(dl).join(`
`)}function tC(o){const e=[];for(const i in o){const s=o[i];s!==!1&&e.push("#define "+i+" "+s)}return e.join(`
`)}function eC(o,e){const i={},s=o.getProgramParameter(e,o.ACTIVE_ATTRIBUTES);for(let l=0;l<s;l++){const f=o.getActiveAttrib(e,l),h=f.name;let d=1;f.type===o.FLOAT_MAT2&&(d=2),f.type===o.FLOAT_MAT3&&(d=3),f.type===o.FLOAT_MAT4&&(d=4),i[h]={type:f.type,location:o.getAttribLocation(e,h),locationSize:d}}return i}function dl(o){return o!==""}function cx(o,e){const i=e.numSpotLightShadows+e.numSpotLightMaps-e.numSpotLightShadowsWithMaps;return o.replace(/NUM_DIR_LIGHTS/g,e.numDirLights).replace(/NUM_SPOT_LIGHTS/g,e.numSpotLights).replace(/NUM_SPOT_LIGHT_MAPS/g,e.numSpotLightMaps).replace(/NUM_SPOT_LIGHT_COORDS/g,i).replace(/NUM_RECT_AREA_LIGHTS/g,e.numRectAreaLights).replace(/NUM_POINT_LIGHTS/g,e.numPointLights).replace(/NUM_HEMI_LIGHTS/g,e.numHemiLights).replace(/NUM_DIR_LIGHT_SHADOWS/g,e.numDirLightShadows).replace(/NUM_SPOT_LIGHT_SHADOWS_WITH_MAPS/g,e.numSpotLightShadowsWithMaps).replace(/NUM_SPOT_LIGHT_SHADOWS/g,e.numSpotLightShadows).replace(/NUM_POINT_LIGHT_SHADOWS/g,e.numPointLightShadows)}function ux(o,e){return o.replace(/NUM_CLIPPING_PLANES/g,e.numClippingPlanes).replace(/UNION_CLIPPING_PLANES/g,e.numClippingPlanes-e.numClipIntersection)}const nC=/^[ \t]*#include +<([\w\d./]+)>/gm;function Pp(o){return o.replace(nC,aC)}const iC=new Map;function aC(o,e){let i=de[e];if(i===void 0){const s=iC.get(e);if(s!==void 0)i=de[s],console.warn('THREE.WebGLRenderer: Shader chunk "%s" has been deprecated. Use "%s" instead.',e,s);else throw new Error("Can not resolve #include <"+e+">")}return Pp(i)}const rC=/#pragma unroll_loop_start\s+for\s*\(\s*int\s+i\s*=\s*(\d+)\s*;\s*i\s*<\s*(\d+)\s*;\s*i\s*\+\+\s*\)\s*{([\s\S]+?)}\s+#pragma unroll_loop_end/g;function fx(o){return o.replace(rC,sC)}function sC(o,e,i,s){let l="";for(let f=parseInt(e);f<parseInt(i);f++)l+=s.replace(/\[\s*i\s*\]/g,"[ "+f+" ]").replace(/UNROLLED_LOOP_INDEX/g,f);return l}function hx(o){let e=`precision ${o.precision} float;
	precision ${o.precision} int;
	precision ${o.precision} sampler2D;
	precision ${o.precision} samplerCube;
	precision ${o.precision} sampler3D;
	precision ${o.precision} sampler2DArray;
	precision ${o.precision} sampler2DShadow;
	precision ${o.precision} samplerCubeShadow;
	precision ${o.precision} sampler2DArrayShadow;
	precision ${o.precision} isampler2D;
	precision ${o.precision} isampler3D;
	precision ${o.precision} isamplerCube;
	precision ${o.precision} isampler2DArray;
	precision ${o.precision} usampler2D;
	precision ${o.precision} usampler3D;
	precision ${o.precision} usamplerCube;
	precision ${o.precision} usampler2DArray;
	`;return o.precision==="highp"?e+=`
#define HIGH_PRECISION`:o.precision==="mediump"?e+=`
#define MEDIUM_PRECISION`:o.precision==="lowp"&&(e+=`
#define LOW_PRECISION`),e}function oC(o){let e="SHADOWMAP_TYPE_BASIC";return o.shadowMapType===Lx?e="SHADOWMAP_TYPE_PCF":o.shadowMapType===WE?e="SHADOWMAP_TYPE_PCF_SOFT":o.shadowMapType===va&&(e="SHADOWMAP_TYPE_VSM"),e}function lC(o){let e="ENVMAP_TYPE_CUBE";if(o.envMap)switch(o.envMapMode){case no:case io:e="ENVMAP_TYPE_CUBE";break;case Ru:e="ENVMAP_TYPE_CUBE_UV";break}return e}function cC(o){let e="ENVMAP_MODE_REFLECTION";if(o.envMap)switch(o.envMapMode){case io:e="ENVMAP_MODE_REFRACTION";break}return e}function uC(o){let e="ENVMAP_BLENDING_NONE";if(o.envMap)switch(o.combine){case Ox:e="ENVMAP_BLENDING_MULTIPLY";break;case hT:e="ENVMAP_BLENDING_MIX";break;case dT:e="ENVMAP_BLENDING_ADD";break}return e}function fC(o){const e=o.envMapCubeUVHeight;if(e===null)return null;const i=Math.log2(e)-2,s=1/e;return{texelWidth:1/(3*Math.max(Math.pow(2,i),112)),texelHeight:s,maxMip:i}}function hC(o,e,i,s){const l=o.getContext(),f=i.defines;let h=i.vertexShader,d=i.fragmentShader;const p=oC(i),_=lC(i),v=cC(i),g=uC(i),S=fC(i),M=$R(i),b=tC(f),C=l.createProgram();let y,x,z=i.glslVersion?"#version "+i.glslVersion+`
`:"";i.isRawShaderMaterial?(y=["#define SHADER_TYPE "+i.shaderType,"#define SHADER_NAME "+i.shaderName,b].filter(dl).join(`
`),y.length>0&&(y+=`
`),x=["#define SHADER_TYPE "+i.shaderType,"#define SHADER_NAME "+i.shaderName,b].filter(dl).join(`
`),x.length>0&&(x+=`
`)):(y=[hx(i),"#define SHADER_TYPE "+i.shaderType,"#define SHADER_NAME "+i.shaderName,b,i.extensionClipCullDistance?"#define USE_CLIP_DISTANCE":"",i.batching?"#define USE_BATCHING":"",i.batchingColor?"#define USE_BATCHING_COLOR":"",i.instancing?"#define USE_INSTANCING":"",i.instancingColor?"#define USE_INSTANCING_COLOR":"",i.instancingMorph?"#define USE_INSTANCING_MORPH":"",i.useFog&&i.fog?"#define USE_FOG":"",i.useFog&&i.fogExp2?"#define FOG_EXP2":"",i.map?"#define USE_MAP":"",i.envMap?"#define USE_ENVMAP":"",i.envMap?"#define "+v:"",i.lightMap?"#define USE_LIGHTMAP":"",i.aoMap?"#define USE_AOMAP":"",i.bumpMap?"#define USE_BUMPMAP":"",i.normalMap?"#define USE_NORMALMAP":"",i.normalMapObjectSpace?"#define USE_NORMALMAP_OBJECTSPACE":"",i.normalMapTangentSpace?"#define USE_NORMALMAP_TANGENTSPACE":"",i.displacementMap?"#define USE_DISPLACEMENTMAP":"",i.emissiveMap?"#define USE_EMISSIVEMAP":"",i.anisotropy?"#define USE_ANISOTROPY":"",i.anisotropyMap?"#define USE_ANISOTROPYMAP":"",i.clearcoatMap?"#define USE_CLEARCOATMAP":"",i.clearcoatRoughnessMap?"#define USE_CLEARCOAT_ROUGHNESSMAP":"",i.clearcoatNormalMap?"#define USE_CLEARCOAT_NORMALMAP":"",i.iridescenceMap?"#define USE_IRIDESCENCEMAP":"",i.iridescenceThicknessMap?"#define USE_IRIDESCENCE_THICKNESSMAP":"",i.specularMap?"#define USE_SPECULARMAP":"",i.specularColorMap?"#define USE_SPECULAR_COLORMAP":"",i.specularIntensityMap?"#define USE_SPECULAR_INTENSITYMAP":"",i.roughnessMap?"#define USE_ROUGHNESSMAP":"",i.metalnessMap?"#define USE_METALNESSMAP":"",i.alphaMap?"#define USE_ALPHAMAP":"",i.alphaHash?"#define USE_ALPHAHASH":"",i.transmission?"#define USE_TRANSMISSION":"",i.transmissionMap?"#define USE_TRANSMISSIONMAP":"",i.thicknessMap?"#define USE_THICKNESSMAP":"",i.sheenColorMap?"#define USE_SHEEN_COLORMAP":"",i.sheenRoughnessMap?"#define USE_SHEEN_ROUGHNESSMAP":"",i.mapUv?"#define MAP_UV "+i.mapUv:"",i.alphaMapUv?"#define ALPHAMAP_UV "+i.alphaMapUv:"",i.lightMapUv?"#define LIGHTMAP_UV "+i.lightMapUv:"",i.aoMapUv?"#define AOMAP_UV "+i.aoMapUv:"",i.emissiveMapUv?"#define EMISSIVEMAP_UV "+i.emissiveMapUv:"",i.bumpMapUv?"#define BUMPMAP_UV "+i.bumpMapUv:"",i.normalMapUv?"#define NORMALMAP_UV "+i.normalMapUv:"",i.displacementMapUv?"#define DISPLACEMENTMAP_UV "+i.displacementMapUv:"",i.metalnessMapUv?"#define METALNESSMAP_UV "+i.metalnessMapUv:"",i.roughnessMapUv?"#define ROUGHNESSMAP_UV "+i.roughnessMapUv:"",i.anisotropyMapUv?"#define ANISOTROPYMAP_UV "+i.anisotropyMapUv:"",i.clearcoatMapUv?"#define CLEARCOATMAP_UV "+i.clearcoatMapUv:"",i.clearcoatNormalMapUv?"#define CLEARCOAT_NORMALMAP_UV "+i.clearcoatNormalMapUv:"",i.clearcoatRoughnessMapUv?"#define CLEARCOAT_ROUGHNESSMAP_UV "+i.clearcoatRoughnessMapUv:"",i.iridescenceMapUv?"#define IRIDESCENCEMAP_UV "+i.iridescenceMapUv:"",i.iridescenceThicknessMapUv?"#define IRIDESCENCE_THICKNESSMAP_UV "+i.iridescenceThicknessMapUv:"",i.sheenColorMapUv?"#define SHEEN_COLORMAP_UV "+i.sheenColorMapUv:"",i.sheenRoughnessMapUv?"#define SHEEN_ROUGHNESSMAP_UV "+i.sheenRoughnessMapUv:"",i.specularMapUv?"#define SPECULARMAP_UV "+i.specularMapUv:"",i.specularColorMapUv?"#define SPECULAR_COLORMAP_UV "+i.specularColorMapUv:"",i.specularIntensityMapUv?"#define SPECULAR_INTENSITYMAP_UV "+i.specularIntensityMapUv:"",i.transmissionMapUv?"#define TRANSMISSIONMAP_UV "+i.transmissionMapUv:"",i.thicknessMapUv?"#define THICKNESSMAP_UV "+i.thicknessMapUv:"",i.vertexTangents&&i.flatShading===!1?"#define USE_TANGENT":"",i.vertexColors?"#define USE_COLOR":"",i.vertexAlphas?"#define USE_COLOR_ALPHA":"",i.vertexUv1s?"#define USE_UV1":"",i.vertexUv2s?"#define USE_UV2":"",i.vertexUv3s?"#define USE_UV3":"",i.pointsUvs?"#define USE_POINTS_UV":"",i.flatShading?"#define FLAT_SHADED":"",i.skinning?"#define USE_SKINNING":"",i.morphTargets?"#define USE_MORPHTARGETS":"",i.morphNormals&&i.flatShading===!1?"#define USE_MORPHNORMALS":"",i.morphColors?"#define USE_MORPHCOLORS":"",i.morphTargetsCount>0?"#define MORPHTARGETS_TEXTURE_STRIDE "+i.morphTextureStride:"",i.morphTargetsCount>0?"#define MORPHTARGETS_COUNT "+i.morphTargetsCount:"",i.doubleSided?"#define DOUBLE_SIDED":"",i.flipSided?"#define FLIP_SIDED":"",i.shadowMapEnabled?"#define USE_SHADOWMAP":"",i.shadowMapEnabled?"#define "+p:"",i.sizeAttenuation?"#define USE_SIZEATTENUATION":"",i.numLightProbes>0?"#define USE_LIGHT_PROBES":"",i.logarithmicDepthBuffer?"#define USE_LOGDEPTHBUF":"",i.reverseDepthBuffer?"#define USE_REVERSEDEPTHBUF":"","uniform mat4 modelMatrix;","uniform mat4 modelViewMatrix;","uniform mat4 projectionMatrix;","uniform mat4 viewMatrix;","uniform mat3 normalMatrix;","uniform vec3 cameraPosition;","uniform bool isOrthographic;","#ifdef USE_INSTANCING","	attribute mat4 instanceMatrix;","#endif","#ifdef USE_INSTANCING_COLOR","	attribute vec3 instanceColor;","#endif","#ifdef USE_INSTANCING_MORPH","	uniform sampler2D morphTexture;","#endif","attribute vec3 position;","attribute vec3 normal;","attribute vec2 uv;","#ifdef USE_UV1","	attribute vec2 uv1;","#endif","#ifdef USE_UV2","	attribute vec2 uv2;","#endif","#ifdef USE_UV3","	attribute vec2 uv3;","#endif","#ifdef USE_TANGENT","	attribute vec4 tangent;","#endif","#if defined( USE_COLOR_ALPHA )","	attribute vec4 color;","#elif defined( USE_COLOR )","	attribute vec3 color;","#endif","#ifdef USE_SKINNING","	attribute vec4 skinIndex;","	attribute vec4 skinWeight;","#endif",`
`].filter(dl).join(`
`),x=[hx(i),"#define SHADER_TYPE "+i.shaderType,"#define SHADER_NAME "+i.shaderName,b,i.useFog&&i.fog?"#define USE_FOG":"",i.useFog&&i.fogExp2?"#define FOG_EXP2":"",i.alphaToCoverage?"#define ALPHA_TO_COVERAGE":"",i.map?"#define USE_MAP":"",i.matcap?"#define USE_MATCAP":"",i.envMap?"#define USE_ENVMAP":"",i.envMap?"#define "+_:"",i.envMap?"#define "+v:"",i.envMap?"#define "+g:"",S?"#define CUBEUV_TEXEL_WIDTH "+S.texelWidth:"",S?"#define CUBEUV_TEXEL_HEIGHT "+S.texelHeight:"",S?"#define CUBEUV_MAX_MIP "+S.maxMip+".0":"",i.lightMap?"#define USE_LIGHTMAP":"",i.aoMap?"#define USE_AOMAP":"",i.bumpMap?"#define USE_BUMPMAP":"",i.normalMap?"#define USE_NORMALMAP":"",i.normalMapObjectSpace?"#define USE_NORMALMAP_OBJECTSPACE":"",i.normalMapTangentSpace?"#define USE_NORMALMAP_TANGENTSPACE":"",i.emissiveMap?"#define USE_EMISSIVEMAP":"",i.anisotropy?"#define USE_ANISOTROPY":"",i.anisotropyMap?"#define USE_ANISOTROPYMAP":"",i.clearcoat?"#define USE_CLEARCOAT":"",i.clearcoatMap?"#define USE_CLEARCOATMAP":"",i.clearcoatRoughnessMap?"#define USE_CLEARCOAT_ROUGHNESSMAP":"",i.clearcoatNormalMap?"#define USE_CLEARCOAT_NORMALMAP":"",i.dispersion?"#define USE_DISPERSION":"",i.iridescence?"#define USE_IRIDESCENCE":"",i.iridescenceMap?"#define USE_IRIDESCENCEMAP":"",i.iridescenceThicknessMap?"#define USE_IRIDESCENCE_THICKNESSMAP":"",i.specularMap?"#define USE_SPECULARMAP":"",i.specularColorMap?"#define USE_SPECULAR_COLORMAP":"",i.specularIntensityMap?"#define USE_SPECULAR_INTENSITYMAP":"",i.roughnessMap?"#define USE_ROUGHNESSMAP":"",i.metalnessMap?"#define USE_METALNESSMAP":"",i.alphaMap?"#define USE_ALPHAMAP":"",i.alphaTest?"#define USE_ALPHATEST":"",i.alphaHash?"#define USE_ALPHAHASH":"",i.sheen?"#define USE_SHEEN":"",i.sheenColorMap?"#define USE_SHEEN_COLORMAP":"",i.sheenRoughnessMap?"#define USE_SHEEN_ROUGHNESSMAP":"",i.transmission?"#define USE_TRANSMISSION":"",i.transmissionMap?"#define USE_TRANSMISSIONMAP":"",i.thicknessMap?"#define USE_THICKNESSMAP":"",i.vertexTangents&&i.flatShading===!1?"#define USE_TANGENT":"",i.vertexColors||i.instancingColor||i.batchingColor?"#define USE_COLOR":"",i.vertexAlphas?"#define USE_COLOR_ALPHA":"",i.vertexUv1s?"#define USE_UV1":"",i.vertexUv2s?"#define USE_UV2":"",i.vertexUv3s?"#define USE_UV3":"",i.pointsUvs?"#define USE_POINTS_UV":"",i.gradientMap?"#define USE_GRADIENTMAP":"",i.flatShading?"#define FLAT_SHADED":"",i.doubleSided?"#define DOUBLE_SIDED":"",i.flipSided?"#define FLIP_SIDED":"",i.shadowMapEnabled?"#define USE_SHADOWMAP":"",i.shadowMapEnabled?"#define "+p:"",i.premultipliedAlpha?"#define PREMULTIPLIED_ALPHA":"",i.numLightProbes>0?"#define USE_LIGHT_PROBES":"",i.decodeVideoTexture?"#define DECODE_VIDEO_TEXTURE":"",i.decodeVideoTextureEmissive?"#define DECODE_VIDEO_TEXTURE_EMISSIVE":"",i.logarithmicDepthBuffer?"#define USE_LOGDEPTHBUF":"",i.reverseDepthBuffer?"#define USE_REVERSEDEPTHBUF":"","uniform mat4 viewMatrix;","uniform vec3 cameraPosition;","uniform bool isOrthographic;",i.toneMapping!==fr?"#define TONE_MAPPING":"",i.toneMapping!==fr?de.tonemapping_pars_fragment:"",i.toneMapping!==fr?QR("toneMapping",i.toneMapping):"",i.dithering?"#define DITHERING":"",i.opaque?"#define OPAQUE":"",de.colorspace_pars_fragment,KR("linearToOutputTexel",i.outputColorSpace),JR(),i.useDepthPacking?"#define DEPTH_PACKING "+i.depthPacking:"",`
`].filter(dl).join(`
`)),h=Pp(h),h=cx(h,i),h=ux(h,i),d=Pp(d),d=cx(d,i),d=ux(d,i),h=fx(h),d=fx(d),i.isRawShaderMaterial!==!0&&(z=`#version 300 es
`,y=[M,"#define attribute in","#define varying out","#define texture2D texture"].join(`
`)+`
`+y,x=["#define varying in",i.glslVersion===bv?"":"layout(location = 0) out highp vec4 pc_fragColor;",i.glslVersion===bv?"":"#define gl_FragColor pc_fragColor","#define gl_FragDepthEXT gl_FragDepth","#define texture2D texture","#define textureCube texture","#define texture2DProj textureProj","#define texture2DLodEXT textureLod","#define texture2DProjLodEXT textureProjLod","#define textureCubeLodEXT textureLod","#define texture2DGradEXT textureGrad","#define texture2DProjGradEXT textureProjGrad","#define textureCubeGradEXT textureGrad"].join(`
`)+`
`+x);const P=z+y+h,U=z+x+d,nt=sx(l,l.VERTEX_SHADER,P),G=sx(l,l.FRAGMENT_SHADER,U);l.attachShader(C,nt),l.attachShader(C,G),i.index0AttributeName!==void 0?l.bindAttribLocation(C,0,i.index0AttributeName):i.morphTargets===!0&&l.bindAttribLocation(C,0,"position"),l.linkProgram(C);function O(B){if(o.debug.checkShaderErrors){const ut=l.getProgramInfoLog(C).trim(),ct=l.getShaderInfoLog(nt).trim(),gt=l.getShaderInfoLog(G).trim();let st=!0,q=!0;if(l.getProgramParameter(C,l.LINK_STATUS)===!1)if(st=!1,typeof o.debug.onShaderError=="function")o.debug.onShaderError(l,C,nt,G);else{const it=lx(l,nt,"vertex"),j=lx(l,G,"fragment");console.error("THREE.WebGLProgram: Shader Error "+l.getError()+" - VALIDATE_STATUS "+l.getProgramParameter(C,l.VALIDATE_STATUS)+`

Material Name: `+B.name+`
Material Type: `+B.type+`

Program Info Log: `+ut+`
`+it+`
`+j)}else ut!==""?console.warn("THREE.WebGLProgram: Program Info Log:",ut):(ct===""||gt==="")&&(q=!1);q&&(B.diagnostics={runnable:st,programLog:ut,vertexShader:{log:ct,prefix:y},fragmentShader:{log:gt,prefix:x}})}l.deleteShader(nt),l.deleteShader(G),F=new Mu(l,C),D=eC(l,C)}let F;this.getUniforms=function(){return F===void 0&&O(this),F};let D;this.getAttributes=function(){return D===void 0&&O(this),D};let w=i.rendererExtensionParallelShaderCompile===!1;return this.isReady=function(){return w===!1&&(w=l.getProgramParameter(C,YR)),w},this.destroy=function(){s.releaseStatesOfProgram(this),l.deleteProgram(C),this.program=void 0},this.type=i.shaderType,this.name=i.shaderName,this.id=WR++,this.cacheKey=e,this.usedTimes=1,this.program=C,this.vertexShader=nt,this.fragmentShader=G,this}let dC=0;class pC{constructor(){this.shaderCache=new Map,this.materialCache=new Map}update(e){const i=e.vertexShader,s=e.fragmentShader,l=this._getShaderStage(i),f=this._getShaderStage(s),h=this._getShaderCacheForMaterial(e);return h.has(l)===!1&&(h.add(l),l.usedTimes++),h.has(f)===!1&&(h.add(f),f.usedTimes++),this}remove(e){const i=this.materialCache.get(e);for(const s of i)s.usedTimes--,s.usedTimes===0&&this.shaderCache.delete(s.code);return this.materialCache.delete(e),this}getVertexShaderID(e){return this._getShaderStage(e.vertexShader).id}getFragmentShaderID(e){return this._getShaderStage(e.fragmentShader).id}dispose(){this.shaderCache.clear(),this.materialCache.clear()}_getShaderCacheForMaterial(e){const i=this.materialCache;let s=i.get(e);return s===void 0&&(s=new Set,i.set(e,s)),s}_getShaderStage(e){const i=this.shaderCache;let s=i.get(e);return s===void 0&&(s=new mC(e),i.set(e,s)),s}}class mC{constructor(e){this.id=dC++,this.code=e,this.usedTimes=0}}function gC(o,e,i,s,l,f,h){const d=new Yp,p=new pC,_=new Set,v=[],g=l.logarithmicDepthBuffer,S=l.vertexTextures;let M=l.precision;const b={MeshDepthMaterial:"depth",MeshDistanceMaterial:"distanceRGBA",MeshNormalMaterial:"normal",MeshBasicMaterial:"basic",MeshLambertMaterial:"lambert",MeshPhongMaterial:"phong",MeshToonMaterial:"toon",MeshStandardMaterial:"physical",MeshPhysicalMaterial:"physical",MeshMatcapMaterial:"matcap",LineBasicMaterial:"basic",LineDashedMaterial:"dashed",PointsMaterial:"points",ShadowMaterial:"shadow",SpriteMaterial:"sprite"};function C(D){return _.add(D),D===0?"uv":`uv${D}`}function y(D,w,B,ut,ct){const gt=ut.fog,st=ct.geometry,q=D.isMeshStandardMaterial?ut.environment:null,it=(D.isMeshStandardMaterial?i:e).get(D.envMap||q),j=it&&it.mapping===Ru?it.image.height:null,St=b[D.type];D.precision!==null&&(M=l.getMaxPrecision(D.precision),M!==D.precision&&console.warn("THREE.WebGLProgram.getParameters:",D.precision,"not supported, using",M,"instead."));const yt=st.morphAttributes.position||st.morphAttributes.normal||st.morphAttributes.color,Gt=yt!==void 0?yt.length:0;let ne=0;st.morphAttributes.position!==void 0&&(ne=1),st.morphAttributes.normal!==void 0&&(ne=2),st.morphAttributes.color!==void 0&&(ne=3);let Dt,A,H,tt;if(St){const Te=Wi[St];Dt=Te.vertexShader,A=Te.fragmentShader}else Dt=D.vertexShader,A=D.fragmentShader,p.update(D),H=p.getVertexShaderID(D),tt=p.getFragmentShaderID(D);const at=o.getRenderTarget(),Mt=o.state.buffers.depth.getReversed(),Ct=ct.isInstancedMesh===!0,Ut=ct.isBatchedMesh===!0,Et=!!D.map,At=!!D.matcap,pe=!!it,X=!!D.aoMap,$e=!!D.lightMap,ae=!!D.bumpMap,Jt=!!D.normalMap,Rt=!!D.displacementMap,he=!!D.emissiveMap,Vt=!!D.metalnessMap,N=!!D.roughnessMap,T=D.anisotropy>0,J=D.clearcoat>0,pt=D.dispersion>0,xt=D.iridescence>0,mt=D.sheen>0,Zt=D.transmission>0,Lt=T&&!!D.anisotropyMap,It=J&&!!D.clearcoatMap,ve=J&&!!D.clearcoatNormalMap,Tt=J&&!!D.clearcoatRoughnessMap,Xt=xt&&!!D.iridescenceMap,te=xt&&!!D.iridescenceThicknessMap,ie=mt&&!!D.sheenColorMap,kt=mt&&!!D.sheenRoughnessMap,_e=!!D.specularMap,le=!!D.specularColorMap,Ie=!!D.specularIntensityMap,V=Zt&&!!D.transmissionMap,Ot=Zt&&!!D.thicknessMap,ft=!!D.gradientMap,vt=!!D.alphaMap,Pt=D.alphaTest>0,Ft=!!D.alphaHash,se=!!D.extensions;let qe=fr;D.toneMapped&&(at===null||at.isXRRenderTarget===!0)&&(qe=o.toneMapping);const hn={shaderID:St,shaderType:D.type,shaderName:D.name,vertexShader:Dt,fragmentShader:A,defines:D.defines,customVertexShaderID:H,customFragmentShaderID:tt,isRawShaderMaterial:D.isRawShaderMaterial===!0,glslVersion:D.glslVersion,precision:M,batching:Ut,batchingColor:Ut&&ct._colorsTexture!==null,instancing:Ct,instancingColor:Ct&&ct.instanceColor!==null,instancingMorph:Ct&&ct.morphTexture!==null,supportsVertexTextures:S,outputColorSpace:at===null?o.outputColorSpace:at.isXRRenderTarget===!0?at.texture.colorSpace:oo,alphaToCoverage:!!D.alphaToCoverage,map:Et,matcap:At,envMap:pe,envMapMode:pe&&it.mapping,envMapCubeUVHeight:j,aoMap:X,lightMap:$e,bumpMap:ae,normalMap:Jt,displacementMap:S&&Rt,emissiveMap:he,normalMapObjectSpace:Jt&&D.normalMapType===TT,normalMapTangentSpace:Jt&&D.normalMapType===Yx,metalnessMap:Vt,roughnessMap:N,anisotropy:T,anisotropyMap:Lt,clearcoat:J,clearcoatMap:It,clearcoatNormalMap:ve,clearcoatRoughnessMap:Tt,dispersion:pt,iridescence:xt,iridescenceMap:Xt,iridescenceThicknessMap:te,sheen:mt,sheenColorMap:ie,sheenRoughnessMap:kt,specularMap:_e,specularColorMap:le,specularIntensityMap:Ie,transmission:Zt,transmissionMap:V,thicknessMap:Ot,gradientMap:ft,opaque:D.transparent===!1&&D.blending===Js&&D.alphaToCoverage===!1,alphaMap:vt,alphaTest:Pt,alphaHash:Ft,combine:D.combine,mapUv:Et&&C(D.map.channel),aoMapUv:X&&C(D.aoMap.channel),lightMapUv:$e&&C(D.lightMap.channel),bumpMapUv:ae&&C(D.bumpMap.channel),normalMapUv:Jt&&C(D.normalMap.channel),displacementMapUv:Rt&&C(D.displacementMap.channel),emissiveMapUv:he&&C(D.emissiveMap.channel),metalnessMapUv:Vt&&C(D.metalnessMap.channel),roughnessMapUv:N&&C(D.roughnessMap.channel),anisotropyMapUv:Lt&&C(D.anisotropyMap.channel),clearcoatMapUv:It&&C(D.clearcoatMap.channel),clearcoatNormalMapUv:ve&&C(D.clearcoatNormalMap.channel),clearcoatRoughnessMapUv:Tt&&C(D.clearcoatRoughnessMap.channel),iridescenceMapUv:Xt&&C(D.iridescenceMap.channel),iridescenceThicknessMapUv:te&&C(D.iridescenceThicknessMap.channel),sheenColorMapUv:ie&&C(D.sheenColorMap.channel),sheenRoughnessMapUv:kt&&C(D.sheenRoughnessMap.channel),specularMapUv:_e&&C(D.specularMap.channel),specularColorMapUv:le&&C(D.specularColorMap.channel),specularIntensityMapUv:Ie&&C(D.specularIntensityMap.channel),transmissionMapUv:V&&C(D.transmissionMap.channel),thicknessMapUv:Ot&&C(D.thicknessMap.channel),alphaMapUv:vt&&C(D.alphaMap.channel),vertexTangents:!!st.attributes.tangent&&(Jt||T),vertexColors:D.vertexColors,vertexAlphas:D.vertexColors===!0&&!!st.attributes.color&&st.attributes.color.itemSize===4,pointsUvs:ct.isPoints===!0&&!!st.attributes.uv&&(Et||vt),fog:!!gt,useFog:D.fog===!0,fogExp2:!!gt&&gt.isFogExp2,flatShading:D.flatShading===!0,sizeAttenuation:D.sizeAttenuation===!0,logarithmicDepthBuffer:g,reverseDepthBuffer:Mt,skinning:ct.isSkinnedMesh===!0,morphTargets:st.morphAttributes.position!==void 0,morphNormals:st.morphAttributes.normal!==void 0,morphColors:st.morphAttributes.color!==void 0,morphTargetsCount:Gt,morphTextureStride:ne,numDirLights:w.directional.length,numPointLights:w.point.length,numSpotLights:w.spot.length,numSpotLightMaps:w.spotLightMap.length,numRectAreaLights:w.rectArea.length,numHemiLights:w.hemi.length,numDirLightShadows:w.directionalShadowMap.length,numPointLightShadows:w.pointShadowMap.length,numSpotLightShadows:w.spotShadowMap.length,numSpotLightShadowsWithMaps:w.numSpotLightShadowsWithMaps,numLightProbes:w.numLightProbes,numClippingPlanes:h.numPlanes,numClipIntersection:h.numIntersection,dithering:D.dithering,shadowMapEnabled:o.shadowMap.enabled&&B.length>0,shadowMapType:o.shadowMap.type,toneMapping:qe,decodeVideoTexture:Et&&D.map.isVideoTexture===!0&&Ce.getTransfer(D.map.colorSpace)===Fe,decodeVideoTextureEmissive:he&&D.emissiveMap.isVideoTexture===!0&&Ce.getTransfer(D.emissiveMap.colorSpace)===Fe,premultipliedAlpha:D.premultipliedAlpha,doubleSided:D.side===xa,flipSided:D.side===Yn,useDepthPacking:D.depthPacking>=0,depthPacking:D.depthPacking||0,index0AttributeName:D.index0AttributeName,extensionClipCullDistance:se&&D.extensions.clipCullDistance===!0&&s.has("WEBGL_clip_cull_distance"),extensionMultiDraw:(se&&D.extensions.multiDraw===!0||Ut)&&s.has("WEBGL_multi_draw"),rendererExtensionParallelShaderCompile:s.has("KHR_parallel_shader_compile"),customProgramCacheKey:D.customProgramCacheKey()};return hn.vertexUv1s=_.has(1),hn.vertexUv2s=_.has(2),hn.vertexUv3s=_.has(3),_.clear(),hn}function x(D){const w=[];if(D.shaderID?w.push(D.shaderID):(w.push(D.customVertexShaderID),w.push(D.customFragmentShaderID)),D.defines!==void 0)for(const B in D.defines)w.push(B),w.push(D.defines[B]);return D.isRawShaderMaterial===!1&&(z(w,D),P(w,D),w.push(o.outputColorSpace)),w.push(D.customProgramCacheKey),w.join()}function z(D,w){D.push(w.precision),D.push(w.outputColorSpace),D.push(w.envMapMode),D.push(w.envMapCubeUVHeight),D.push(w.mapUv),D.push(w.alphaMapUv),D.push(w.lightMapUv),D.push(w.aoMapUv),D.push(w.bumpMapUv),D.push(w.normalMapUv),D.push(w.displacementMapUv),D.push(w.emissiveMapUv),D.push(w.metalnessMapUv),D.push(w.roughnessMapUv),D.push(w.anisotropyMapUv),D.push(w.clearcoatMapUv),D.push(w.clearcoatNormalMapUv),D.push(w.clearcoatRoughnessMapUv),D.push(w.iridescenceMapUv),D.push(w.iridescenceThicknessMapUv),D.push(w.sheenColorMapUv),D.push(w.sheenRoughnessMapUv),D.push(w.specularMapUv),D.push(w.specularColorMapUv),D.push(w.specularIntensityMapUv),D.push(w.transmissionMapUv),D.push(w.thicknessMapUv),D.push(w.combine),D.push(w.fogExp2),D.push(w.sizeAttenuation),D.push(w.morphTargetsCount),D.push(w.morphAttributeCount),D.push(w.numDirLights),D.push(w.numPointLights),D.push(w.numSpotLights),D.push(w.numSpotLightMaps),D.push(w.numHemiLights),D.push(w.numRectAreaLights),D.push(w.numDirLightShadows),D.push(w.numPointLightShadows),D.push(w.numSpotLightShadows),D.push(w.numSpotLightShadowsWithMaps),D.push(w.numLightProbes),D.push(w.shadowMapType),D.push(w.toneMapping),D.push(w.numClippingPlanes),D.push(w.numClipIntersection),D.push(w.depthPacking)}function P(D,w){d.disableAll(),w.supportsVertexTextures&&d.enable(0),w.instancing&&d.enable(1),w.instancingColor&&d.enable(2),w.instancingMorph&&d.enable(3),w.matcap&&d.enable(4),w.envMap&&d.enable(5),w.normalMapObjectSpace&&d.enable(6),w.normalMapTangentSpace&&d.enable(7),w.clearcoat&&d.enable(8),w.iridescence&&d.enable(9),w.alphaTest&&d.enable(10),w.vertexColors&&d.enable(11),w.vertexAlphas&&d.enable(12),w.vertexUv1s&&d.enable(13),w.vertexUv2s&&d.enable(14),w.vertexUv3s&&d.enable(15),w.vertexTangents&&d.enable(16),w.anisotropy&&d.enable(17),w.alphaHash&&d.enable(18),w.batching&&d.enable(19),w.dispersion&&d.enable(20),w.batchingColor&&d.enable(21),D.push(d.mask),d.disableAll(),w.fog&&d.enable(0),w.useFog&&d.enable(1),w.flatShading&&d.enable(2),w.logarithmicDepthBuffer&&d.enable(3),w.reverseDepthBuffer&&d.enable(4),w.skinning&&d.enable(5),w.morphTargets&&d.enable(6),w.morphNormals&&d.enable(7),w.morphColors&&d.enable(8),w.premultipliedAlpha&&d.enable(9),w.shadowMapEnabled&&d.enable(10),w.doubleSided&&d.enable(11),w.flipSided&&d.enable(12),w.useDepthPacking&&d.enable(13),w.dithering&&d.enable(14),w.transmission&&d.enable(15),w.sheen&&d.enable(16),w.opaque&&d.enable(17),w.pointsUvs&&d.enable(18),w.decodeVideoTexture&&d.enable(19),w.decodeVideoTextureEmissive&&d.enable(20),w.alphaToCoverage&&d.enable(21),D.push(d.mask)}function U(D){const w=b[D.type];let B;if(w){const ut=Wi[w];B=$T.clone(ut.uniforms)}else B=D.uniforms;return B}function nt(D,w){let B;for(let ut=0,ct=v.length;ut<ct;ut++){const gt=v[ut];if(gt.cacheKey===w){B=gt,++B.usedTimes;break}}return B===void 0&&(B=new hC(o,w,D,f),v.push(B)),B}function G(D){if(--D.usedTimes===0){const w=v.indexOf(D);v[w]=v[v.length-1],v.pop(),D.destroy()}}function O(D){p.remove(D)}function F(){p.dispose()}return{getParameters:y,getProgramCacheKey:x,getUniforms:U,acquireProgram:nt,releaseProgram:G,releaseShaderCache:O,programs:v,dispose:F}}function _C(){let o=new WeakMap;function e(h){return o.has(h)}function i(h){let d=o.get(h);return d===void 0&&(d={},o.set(h,d)),d}function s(h){o.delete(h)}function l(h,d,p){o.get(h)[d]=p}function f(){o=new WeakMap}return{has:e,get:i,remove:s,update:l,dispose:f}}function vC(o,e){return o.groupOrder!==e.groupOrder?o.groupOrder-e.groupOrder:o.renderOrder!==e.renderOrder?o.renderOrder-e.renderOrder:o.material.id!==e.material.id?o.material.id-e.material.id:o.z!==e.z?o.z-e.z:o.id-e.id}function dx(o,e){return o.groupOrder!==e.groupOrder?o.groupOrder-e.groupOrder:o.renderOrder!==e.renderOrder?o.renderOrder-e.renderOrder:o.z!==e.z?e.z-o.z:o.id-e.id}function px(){const o=[];let e=0;const i=[],s=[],l=[];function f(){e=0,i.length=0,s.length=0,l.length=0}function h(g,S,M,b,C,y){let x=o[e];return x===void 0?(x={id:g.id,object:g,geometry:S,material:M,groupOrder:b,renderOrder:g.renderOrder,z:C,group:y},o[e]=x):(x.id=g.id,x.object=g,x.geometry=S,x.material=M,x.groupOrder=b,x.renderOrder=g.renderOrder,x.z=C,x.group=y),e++,x}function d(g,S,M,b,C,y){const x=h(g,S,M,b,C,y);M.transmission>0?s.push(x):M.transparent===!0?l.push(x):i.push(x)}function p(g,S,M,b,C,y){const x=h(g,S,M,b,C,y);M.transmission>0?s.unshift(x):M.transparent===!0?l.unshift(x):i.unshift(x)}function _(g,S){i.length>1&&i.sort(g||vC),s.length>1&&s.sort(S||dx),l.length>1&&l.sort(S||dx)}function v(){for(let g=e,S=o.length;g<S;g++){const M=o[g];if(M.id===null)break;M.id=null,M.object=null,M.geometry=null,M.material=null,M.group=null}}return{opaque:i,transmissive:s,transparent:l,init:f,push:d,unshift:p,finish:v,sort:_}}function xC(){let o=new WeakMap;function e(s,l){const f=o.get(s);let h;return f===void 0?(h=new px,o.set(s,[h])):l>=f.length?(h=new px,f.push(h)):h=f[l],h}function i(){o=new WeakMap}return{get:e,dispose:i}}function SC(){const o={};return{get:function(e){if(o[e.id]!==void 0)return o[e.id];let i;switch(e.type){case"DirectionalLight":i={direction:new rt,color:new Ee};break;case"SpotLight":i={position:new rt,direction:new rt,color:new Ee,distance:0,coneCos:0,penumbraCos:0,decay:0};break;case"PointLight":i={position:new rt,color:new Ee,distance:0,decay:0};break;case"HemisphereLight":i={direction:new rt,skyColor:new Ee,groundColor:new Ee};break;case"RectAreaLight":i={color:new Ee,position:new rt,halfWidth:new rt,halfHeight:new rt};break}return o[e.id]=i,i}}}function yC(){const o={};return{get:function(e){if(o[e.id]!==void 0)return o[e.id];let i;switch(e.type){case"DirectionalLight":i={shadowIntensity:1,shadowBias:0,shadowNormalBias:0,shadowRadius:1,shadowMapSize:new Ue};break;case"SpotLight":i={shadowIntensity:1,shadowBias:0,shadowNormalBias:0,shadowRadius:1,shadowMapSize:new Ue};break;case"PointLight":i={shadowIntensity:1,shadowBias:0,shadowNormalBias:0,shadowRadius:1,shadowMapSize:new Ue,shadowCameraNear:1,shadowCameraFar:1e3};break}return o[e.id]=i,i}}}let MC=0;function EC(o,e){return(e.castShadow?2:0)-(o.castShadow?2:0)+(e.map?1:0)-(o.map?1:0)}function TC(o){const e=new SC,i=yC(),s={version:0,hash:{directionalLength:-1,pointLength:-1,spotLength:-1,rectAreaLength:-1,hemiLength:-1,numDirectionalShadows:-1,numPointShadows:-1,numSpotShadows:-1,numSpotMaps:-1,numLightProbes:-1},ambient:[0,0,0],probe:[],directional:[],directionalShadow:[],directionalShadowMap:[],directionalShadowMatrix:[],spot:[],spotLightMap:[],spotShadow:[],spotShadowMap:[],spotLightMatrix:[],rectArea:[],rectAreaLTC1:null,rectAreaLTC2:null,point:[],pointShadow:[],pointShadowMap:[],pointShadowMatrix:[],hemi:[],numSpotLightShadowsWithMaps:0,numLightProbes:0};for(let _=0;_<9;_++)s.probe.push(new rt);const l=new rt,f=new We,h=new We;function d(_){let v=0,g=0,S=0;for(let D=0;D<9;D++)s.probe[D].set(0,0,0);let M=0,b=0,C=0,y=0,x=0,z=0,P=0,U=0,nt=0,G=0,O=0;_.sort(EC);for(let D=0,w=_.length;D<w;D++){const B=_[D],ut=B.color,ct=B.intensity,gt=B.distance,st=B.shadow&&B.shadow.map?B.shadow.map.texture:null;if(B.isAmbientLight)v+=ut.r*ct,g+=ut.g*ct,S+=ut.b*ct;else if(B.isLightProbe){for(let q=0;q<9;q++)s.probe[q].addScaledVector(B.sh.coefficients[q],ct);O++}else if(B.isDirectionalLight){const q=e.get(B);if(q.color.copy(B.color).multiplyScalar(B.intensity),B.castShadow){const it=B.shadow,j=i.get(B);j.shadowIntensity=it.intensity,j.shadowBias=it.bias,j.shadowNormalBias=it.normalBias,j.shadowRadius=it.radius,j.shadowMapSize=it.mapSize,s.directionalShadow[M]=j,s.directionalShadowMap[M]=st,s.directionalShadowMatrix[M]=B.shadow.matrix,z++}s.directional[M]=q,M++}else if(B.isSpotLight){const q=e.get(B);q.position.setFromMatrixPosition(B.matrixWorld),q.color.copy(ut).multiplyScalar(ct),q.distance=gt,q.coneCos=Math.cos(B.angle),q.penumbraCos=Math.cos(B.angle*(1-B.penumbra)),q.decay=B.decay,s.spot[C]=q;const it=B.shadow;if(B.map&&(s.spotLightMap[nt]=B.map,nt++,it.updateMatrices(B),B.castShadow&&G++),s.spotLightMatrix[C]=it.matrix,B.castShadow){const j=i.get(B);j.shadowIntensity=it.intensity,j.shadowBias=it.bias,j.shadowNormalBias=it.normalBias,j.shadowRadius=it.radius,j.shadowMapSize=it.mapSize,s.spotShadow[C]=j,s.spotShadowMap[C]=st,U++}C++}else if(B.isRectAreaLight){const q=e.get(B);q.color.copy(ut).multiplyScalar(ct),q.halfWidth.set(B.width*.5,0,0),q.halfHeight.set(0,B.height*.5,0),s.rectArea[y]=q,y++}else if(B.isPointLight){const q=e.get(B);if(q.color.copy(B.color).multiplyScalar(B.intensity),q.distance=B.distance,q.decay=B.decay,B.castShadow){const it=B.shadow,j=i.get(B);j.shadowIntensity=it.intensity,j.shadowBias=it.bias,j.shadowNormalBias=it.normalBias,j.shadowRadius=it.radius,j.shadowMapSize=it.mapSize,j.shadowCameraNear=it.camera.near,j.shadowCameraFar=it.camera.far,s.pointShadow[b]=j,s.pointShadowMap[b]=st,s.pointShadowMatrix[b]=B.shadow.matrix,P++}s.point[b]=q,b++}else if(B.isHemisphereLight){const q=e.get(B);q.skyColor.copy(B.color).multiplyScalar(ct),q.groundColor.copy(B.groundColor).multiplyScalar(ct),s.hemi[x]=q,x++}}y>0&&(o.has("OES_texture_float_linear")===!0?(s.rectAreaLTC1=Nt.LTC_FLOAT_1,s.rectAreaLTC2=Nt.LTC_FLOAT_2):(s.rectAreaLTC1=Nt.LTC_HALF_1,s.rectAreaLTC2=Nt.LTC_HALF_2)),s.ambient[0]=v,s.ambient[1]=g,s.ambient[2]=S;const F=s.hash;(F.directionalLength!==M||F.pointLength!==b||F.spotLength!==C||F.rectAreaLength!==y||F.hemiLength!==x||F.numDirectionalShadows!==z||F.numPointShadows!==P||F.numSpotShadows!==U||F.numSpotMaps!==nt||F.numLightProbes!==O)&&(s.directional.length=M,s.spot.length=C,s.rectArea.length=y,s.point.length=b,s.hemi.length=x,s.directionalShadow.length=z,s.directionalShadowMap.length=z,s.pointShadow.length=P,s.pointShadowMap.length=P,s.spotShadow.length=U,s.spotShadowMap.length=U,s.directionalShadowMatrix.length=z,s.pointShadowMatrix.length=P,s.spotLightMatrix.length=U+nt-G,s.spotLightMap.length=nt,s.numSpotLightShadowsWithMaps=G,s.numLightProbes=O,F.directionalLength=M,F.pointLength=b,F.spotLength=C,F.rectAreaLength=y,F.hemiLength=x,F.numDirectionalShadows=z,F.numPointShadows=P,F.numSpotShadows=U,F.numSpotMaps=nt,F.numLightProbes=O,s.version=MC++)}function p(_,v){let g=0,S=0,M=0,b=0,C=0;const y=v.matrixWorldInverse;for(let x=0,z=_.length;x<z;x++){const P=_[x];if(P.isDirectionalLight){const U=s.directional[g];U.direction.setFromMatrixPosition(P.matrixWorld),l.setFromMatrixPosition(P.target.matrixWorld),U.direction.sub(l),U.direction.transformDirection(y),g++}else if(P.isSpotLight){const U=s.spot[M];U.position.setFromMatrixPosition(P.matrixWorld),U.position.applyMatrix4(y),U.direction.setFromMatrixPosition(P.matrixWorld),l.setFromMatrixPosition(P.target.matrixWorld),U.direction.sub(l),U.direction.transformDirection(y),M++}else if(P.isRectAreaLight){const U=s.rectArea[b];U.position.setFromMatrixPosition(P.matrixWorld),U.position.applyMatrix4(y),h.identity(),f.copy(P.matrixWorld),f.premultiply(y),h.extractRotation(f),U.halfWidth.set(P.width*.5,0,0),U.halfHeight.set(0,P.height*.5,0),U.halfWidth.applyMatrix4(h),U.halfHeight.applyMatrix4(h),b++}else if(P.isPointLight){const U=s.point[S];U.position.setFromMatrixPosition(P.matrixWorld),U.position.applyMatrix4(y),S++}else if(P.isHemisphereLight){const U=s.hemi[C];U.direction.setFromMatrixPosition(P.matrixWorld),U.direction.transformDirection(y),C++}}}return{setup:d,setupView:p,state:s}}function mx(o){const e=new TC(o),i=[],s=[];function l(v){_.camera=v,i.length=0,s.length=0}function f(v){i.push(v)}function h(v){s.push(v)}function d(){e.setup(i)}function p(v){e.setupView(i,v)}const _={lightsArray:i,shadowsArray:s,camera:null,lights:e,transmissionRenderTarget:{}};return{init:l,state:_,setupLights:d,setupLightsView:p,pushLight:f,pushShadow:h}}function bC(o){let e=new WeakMap;function i(l,f=0){const h=e.get(l);let d;return h===void 0?(d=new mx(o),e.set(l,[d])):f>=h.length?(d=new mx(o),h.push(d)):d=h[f],d}function s(){e=new WeakMap}return{get:i,dispose:s}}class AC extends co{static get type(){return"MeshDepthMaterial"}constructor(e){super(),this.isMeshDepthMaterial=!0,this.depthPacking=MT,this.map=null,this.alphaMap=null,this.displacementMap=null,this.displacementScale=1,this.displacementBias=0,this.wireframe=!1,this.wireframeLinewidth=1,this.setValues(e)}copy(e){return super.copy(e),this.depthPacking=e.depthPacking,this.map=e.map,this.alphaMap=e.alphaMap,this.displacementMap=e.displacementMap,this.displacementScale=e.displacementScale,this.displacementBias=e.displacementBias,this.wireframe=e.wireframe,this.wireframeLinewidth=e.wireframeLinewidth,this}}class RC extends co{static get type(){return"MeshDistanceMaterial"}constructor(e){super(),this.isMeshDistanceMaterial=!0,this.map=null,this.alphaMap=null,this.displacementMap=null,this.displacementScale=1,this.displacementBias=0,this.setValues(e)}copy(e){return super.copy(e),this.map=e.map,this.alphaMap=e.alphaMap,this.displacementMap=e.displacementMap,this.displacementScale=e.displacementScale,this.displacementBias=e.displacementBias,this}}const CC=`void main() {
	gl_Position = vec4( position, 1.0 );
}`,wC=`uniform sampler2D shadow_pass;
uniform vec2 resolution;
uniform float radius;
#include <packing>
void main() {
	const float samples = float( VSM_SAMPLES );
	float mean = 0.0;
	float squared_mean = 0.0;
	float uvStride = samples <= 1.0 ? 0.0 : 2.0 / ( samples - 1.0 );
	float uvStart = samples <= 1.0 ? 0.0 : - 1.0;
	for ( float i = 0.0; i < samples; i ++ ) {
		float uvOffset = uvStart + i * uvStride;
		#ifdef HORIZONTAL_PASS
			vec2 distribution = unpackRGBATo2Half( texture2D( shadow_pass, ( gl_FragCoord.xy + vec2( uvOffset, 0.0 ) * radius ) / resolution ) );
			mean += distribution.x;
			squared_mean += distribution.y * distribution.y + distribution.x * distribution.x;
		#else
			float depth = unpackRGBAToDepth( texture2D( shadow_pass, ( gl_FragCoord.xy + vec2( 0.0, uvOffset ) * radius ) / resolution ) );
			mean += depth;
			squared_mean += depth * depth;
		#endif
	}
	mean = mean / samples;
	squared_mean = squared_mean / samples;
	float std_dev = sqrt( squared_mean - mean * mean );
	gl_FragColor = pack2HalfToRGBA( vec2( mean, std_dev ) );
}`;function DC(o,e,i){let s=new jp;const l=new Ue,f=new Ue,h=new Je,d=new AC({depthPacking:ET}),p=new RC,_={},v=i.maxTextureSize,g={[hr]:Yn,[Yn]:hr,[xa]:xa},S=new dr({defines:{VSM_SAMPLES:8},uniforms:{shadow_pass:{value:null},resolution:{value:new Ue},radius:{value:4}},vertexShader:CC,fragmentShader:wC}),M=S.clone();M.defines.HORIZONTAL_PASS=1;const b=new yi;b.setAttribute("position",new oi(new Float32Array([-1,-1,.5,3,-1,.5,-1,3,.5]),3));const C=new Li(b,S),y=this;this.enabled=!1,this.autoUpdate=!0,this.needsUpdate=!1,this.type=Lx;let x=this.type;this.render=function(G,O,F){if(y.enabled===!1||y.autoUpdate===!1&&y.needsUpdate===!1||G.length===0)return;const D=o.getRenderTarget(),w=o.getActiveCubeFace(),B=o.getActiveMipmapLevel(),ut=o.state;ut.setBlending(ur),ut.buffers.color.setClear(1,1,1,1),ut.buffers.depth.setTest(!0),ut.setScissorTest(!1);const ct=x!==va&&this.type===va,gt=x===va&&this.type!==va;for(let st=0,q=G.length;st<q;st++){const it=G[st],j=it.shadow;if(j===void 0){console.warn("THREE.WebGLShadowMap:",it,"has no shadow.");continue}if(j.autoUpdate===!1&&j.needsUpdate===!1)continue;l.copy(j.mapSize);const St=j.getFrameExtents();if(l.multiply(St),f.copy(j.mapSize),(l.x>v||l.y>v)&&(l.x>v&&(f.x=Math.floor(v/St.x),l.x=f.x*St.x,j.mapSize.x=f.x),l.y>v&&(f.y=Math.floor(v/St.y),l.y=f.y*St.y,j.mapSize.y=f.y)),j.map===null||ct===!0||gt===!0){const Gt=this.type!==va?{minFilter:Oi,magFilter:Oi}:{};j.map!==null&&j.map.dispose(),j.map=new Kr(l.x,l.y,Gt),j.map.texture.name=it.name+".shadowMap",j.camera.updateProjectionMatrix()}o.setRenderTarget(j.map),o.clear();const yt=j.getViewportCount();for(let Gt=0;Gt<yt;Gt++){const ne=j.getViewport(Gt);h.set(f.x*ne.x,f.y*ne.y,f.x*ne.z,f.y*ne.w),ut.viewport(h),j.updateMatrices(it,Gt),s=j.getFrustum(),U(O,F,j.camera,it,this.type)}j.isPointLightShadow!==!0&&this.type===va&&z(j,F),j.needsUpdate=!1}x=this.type,y.needsUpdate=!1,o.setRenderTarget(D,w,B)};function z(G,O){const F=e.update(C);S.defines.VSM_SAMPLES!==G.blurSamples&&(S.defines.VSM_SAMPLES=G.blurSamples,M.defines.VSM_SAMPLES=G.blurSamples,S.needsUpdate=!0,M.needsUpdate=!0),G.mapPass===null&&(G.mapPass=new Kr(l.x,l.y)),S.uniforms.shadow_pass.value=G.map.texture,S.uniforms.resolution.value=G.mapSize,S.uniforms.radius.value=G.radius,o.setRenderTarget(G.mapPass),o.clear(),o.renderBufferDirect(O,null,F,S,C,null),M.uniforms.shadow_pass.value=G.mapPass.texture,M.uniforms.resolution.value=G.mapSize,M.uniforms.radius.value=G.radius,o.setRenderTarget(G.map),o.clear(),o.renderBufferDirect(O,null,F,M,C,null)}function P(G,O,F,D){let w=null;const B=F.isPointLight===!0?G.customDistanceMaterial:G.customDepthMaterial;if(B!==void 0)w=B;else if(w=F.isPointLight===!0?p:d,o.localClippingEnabled&&O.clipShadows===!0&&Array.isArray(O.clippingPlanes)&&O.clippingPlanes.length!==0||O.displacementMap&&O.displacementScale!==0||O.alphaMap&&O.alphaTest>0||O.map&&O.alphaTest>0){const ut=w.uuid,ct=O.uuid;let gt=_[ut];gt===void 0&&(gt={},_[ut]=gt);let st=gt[ct];st===void 0&&(st=w.clone(),gt[ct]=st,O.addEventListener("dispose",nt)),w=st}if(w.visible=O.visible,w.wireframe=O.wireframe,D===va?w.side=O.shadowSide!==null?O.shadowSide:O.side:w.side=O.shadowSide!==null?O.shadowSide:g[O.side],w.alphaMap=O.alphaMap,w.alphaTest=O.alphaTest,w.map=O.map,w.clipShadows=O.clipShadows,w.clippingPlanes=O.clippingPlanes,w.clipIntersection=O.clipIntersection,w.displacementMap=O.displacementMap,w.displacementScale=O.displacementScale,w.displacementBias=O.displacementBias,w.wireframeLinewidth=O.wireframeLinewidth,w.linewidth=O.linewidth,F.isPointLight===!0&&w.isMeshDistanceMaterial===!0){const ut=o.properties.get(w);ut.light=F}return w}function U(G,O,F,D,w){if(G.visible===!1)return;if(G.layers.test(O.layers)&&(G.isMesh||G.isLine||G.isPoints)&&(G.castShadow||G.receiveShadow&&w===va)&&(!G.frustumCulled||s.intersectsObject(G))){G.modelViewMatrix.multiplyMatrices(F.matrixWorldInverse,G.matrixWorld);const ct=e.update(G),gt=G.material;if(Array.isArray(gt)){const st=ct.groups;for(let q=0,it=st.length;q<it;q++){const j=st[q],St=gt[j.materialIndex];if(St&&St.visible){const yt=P(G,St,D,w);G.onBeforeShadow(o,G,O,F,ct,yt,j),o.renderBufferDirect(F,null,ct,yt,G,j),G.onAfterShadow(o,G,O,F,ct,yt,j)}}}else if(gt.visible){const st=P(G,gt,D,w);G.onBeforeShadow(o,G,O,F,ct,st,null),o.renderBufferDirect(F,null,ct,st,G,null),G.onAfterShadow(o,G,O,F,ct,st,null)}}const ut=G.children;for(let ct=0,gt=ut.length;ct<gt;ct++)U(ut[ct],O,F,D,w)}function nt(G){G.target.removeEventListener("dispose",nt);for(const F in _){const D=_[F],w=G.target.uuid;w in D&&(D[w].dispose(),delete D[w])}}}const UC={[Qd]:Jd,[$d]:np,[tp]:ip,[eo]:ep,[Jd]:Qd,[np]:$d,[ip]:tp,[ep]:eo};function NC(o,e){function i(){let V=!1;const Ot=new Je;let ft=null;const vt=new Je(0,0,0,0);return{setMask:function(Pt){ft!==Pt&&!V&&(o.colorMask(Pt,Pt,Pt,Pt),ft=Pt)},setLocked:function(Pt){V=Pt},setClear:function(Pt,Ft,se,qe,hn){hn===!0&&(Pt*=qe,Ft*=qe,se*=qe),Ot.set(Pt,Ft,se,qe),vt.equals(Ot)===!1&&(o.clearColor(Pt,Ft,se,qe),vt.copy(Ot))},reset:function(){V=!1,ft=null,vt.set(-1,0,0,0)}}}function s(){let V=!1,Ot=!1,ft=null,vt=null,Pt=null;return{setReversed:function(Ft){if(Ot!==Ft){const se=e.get("EXT_clip_control");Ot?se.clipControlEXT(se.LOWER_LEFT_EXT,se.ZERO_TO_ONE_EXT):se.clipControlEXT(se.LOWER_LEFT_EXT,se.NEGATIVE_ONE_TO_ONE_EXT);const qe=Pt;Pt=null,this.setClear(qe)}Ot=Ft},getReversed:function(){return Ot},setTest:function(Ft){Ft?at(o.DEPTH_TEST):Mt(o.DEPTH_TEST)},setMask:function(Ft){ft!==Ft&&!V&&(o.depthMask(Ft),ft=Ft)},setFunc:function(Ft){if(Ot&&(Ft=UC[Ft]),vt!==Ft){switch(Ft){case Qd:o.depthFunc(o.NEVER);break;case Jd:o.depthFunc(o.ALWAYS);break;case $d:o.depthFunc(o.LESS);break;case eo:o.depthFunc(o.LEQUAL);break;case tp:o.depthFunc(o.EQUAL);break;case ep:o.depthFunc(o.GEQUAL);break;case np:o.depthFunc(o.GREATER);break;case ip:o.depthFunc(o.NOTEQUAL);break;default:o.depthFunc(o.LEQUAL)}vt=Ft}},setLocked:function(Ft){V=Ft},setClear:function(Ft){Pt!==Ft&&(Ot&&(Ft=1-Ft),o.clearDepth(Ft),Pt=Ft)},reset:function(){V=!1,ft=null,vt=null,Pt=null,Ot=!1}}}function l(){let V=!1,Ot=null,ft=null,vt=null,Pt=null,Ft=null,se=null,qe=null,hn=null;return{setTest:function(Te){V||(Te?at(o.STENCIL_TEST):Mt(o.STENCIL_TEST))},setMask:function(Te){Ot!==Te&&!V&&(o.stencilMask(Te),Ot=Te)},setFunc:function(Te,Xe,dn){(ft!==Te||vt!==Xe||Pt!==dn)&&(o.stencilFunc(Te,Xe,dn),ft=Te,vt=Xe,Pt=dn)},setOp:function(Te,Xe,dn){(Ft!==Te||se!==Xe||qe!==dn)&&(o.stencilOp(Te,Xe,dn),Ft=Te,se=Xe,qe=dn)},setLocked:function(Te){V=Te},setClear:function(Te){hn!==Te&&(o.clearStencil(Te),hn=Te)},reset:function(){V=!1,Ot=null,ft=null,vt=null,Pt=null,Ft=null,se=null,qe=null,hn=null}}}const f=new i,h=new s,d=new l,p=new WeakMap,_=new WeakMap;let v={},g={},S=new WeakMap,M=[],b=null,C=!1,y=null,x=null,z=null,P=null,U=null,nt=null,G=null,O=new Ee(0,0,0),F=0,D=!1,w=null,B=null,ut=null,ct=null,gt=null;const st=o.getParameter(o.MAX_COMBINED_TEXTURE_IMAGE_UNITS);let q=!1,it=0;const j=o.getParameter(o.VERSION);j.indexOf("WebGL")!==-1?(it=parseFloat(/^WebGL (\d)/.exec(j)[1]),q=it>=1):j.indexOf("OpenGL ES")!==-1&&(it=parseFloat(/^OpenGL ES (\d)/.exec(j)[1]),q=it>=2);let St=null,yt={};const Gt=o.getParameter(o.SCISSOR_BOX),ne=o.getParameter(o.VIEWPORT),Dt=new Je().fromArray(Gt),A=new Je().fromArray(ne);function H(V,Ot,ft,vt){const Pt=new Uint8Array(4),Ft=o.createTexture();o.bindTexture(V,Ft),o.texParameteri(V,o.TEXTURE_MIN_FILTER,o.NEAREST),o.texParameteri(V,o.TEXTURE_MAG_FILTER,o.NEAREST);for(let se=0;se<ft;se++)V===o.TEXTURE_3D||V===o.TEXTURE_2D_ARRAY?o.texImage3D(Ot,0,o.RGBA,1,1,vt,0,o.RGBA,o.UNSIGNED_BYTE,Pt):o.texImage2D(Ot+se,0,o.RGBA,1,1,0,o.RGBA,o.UNSIGNED_BYTE,Pt);return Ft}const tt={};tt[o.TEXTURE_2D]=H(o.TEXTURE_2D,o.TEXTURE_2D,1),tt[o.TEXTURE_CUBE_MAP]=H(o.TEXTURE_CUBE_MAP,o.TEXTURE_CUBE_MAP_POSITIVE_X,6),tt[o.TEXTURE_2D_ARRAY]=H(o.TEXTURE_2D_ARRAY,o.TEXTURE_2D_ARRAY,1,1),tt[o.TEXTURE_3D]=H(o.TEXTURE_3D,o.TEXTURE_3D,1,1),f.setClear(0,0,0,1),h.setClear(1),d.setClear(0),at(o.DEPTH_TEST),h.setFunc(eo),ae(!1),Jt(xv),at(o.CULL_FACE),X(ur);function at(V){v[V]!==!0&&(o.enable(V),v[V]=!0)}function Mt(V){v[V]!==!1&&(o.disable(V),v[V]=!1)}function Ct(V,Ot){return g[V]!==Ot?(o.bindFramebuffer(V,Ot),g[V]=Ot,V===o.DRAW_FRAMEBUFFER&&(g[o.FRAMEBUFFER]=Ot),V===o.FRAMEBUFFER&&(g[o.DRAW_FRAMEBUFFER]=Ot),!0):!1}function Ut(V,Ot){let ft=M,vt=!1;if(V){ft=S.get(Ot),ft===void 0&&(ft=[],S.set(Ot,ft));const Pt=V.textures;if(ft.length!==Pt.length||ft[0]!==o.COLOR_ATTACHMENT0){for(let Ft=0,se=Pt.length;Ft<se;Ft++)ft[Ft]=o.COLOR_ATTACHMENT0+Ft;ft.length=Pt.length,vt=!0}}else ft[0]!==o.BACK&&(ft[0]=o.BACK,vt=!0);vt&&o.drawBuffers(ft)}function Et(V){return b!==V?(o.useProgram(V),b=V,!0):!1}const At={[qr]:o.FUNC_ADD,[ZE]:o.FUNC_SUBTRACT,[KE]:o.FUNC_REVERSE_SUBTRACT};At[QE]=o.MIN,At[JE]=o.MAX;const pe={[$E]:o.ZERO,[tT]:o.ONE,[eT]:o.SRC_COLOR,[Zd]:o.SRC_ALPHA,[oT]:o.SRC_ALPHA_SATURATE,[rT]:o.DST_COLOR,[iT]:o.DST_ALPHA,[nT]:o.ONE_MINUS_SRC_COLOR,[Kd]:o.ONE_MINUS_SRC_ALPHA,[sT]:o.ONE_MINUS_DST_COLOR,[aT]:o.ONE_MINUS_DST_ALPHA,[lT]:o.CONSTANT_COLOR,[cT]:o.ONE_MINUS_CONSTANT_COLOR,[uT]:o.CONSTANT_ALPHA,[fT]:o.ONE_MINUS_CONSTANT_ALPHA};function X(V,Ot,ft,vt,Pt,Ft,se,qe,hn,Te){if(V===ur){C===!0&&(Mt(o.BLEND),C=!1);return}if(C===!1&&(at(o.BLEND),C=!0),V!==jE){if(V!==y||Te!==D){if((x!==qr||U!==qr)&&(o.blendEquation(o.FUNC_ADD),x=qr,U=qr),Te)switch(V){case Js:o.blendFuncSeparate(o.ONE,o.ONE_MINUS_SRC_ALPHA,o.ONE,o.ONE_MINUS_SRC_ALPHA);break;case Sv:o.blendFunc(o.ONE,o.ONE);break;case yv:o.blendFuncSeparate(o.ZERO,o.ONE_MINUS_SRC_COLOR,o.ZERO,o.ONE);break;case Mv:o.blendFuncSeparate(o.ZERO,o.SRC_COLOR,o.ZERO,o.SRC_ALPHA);break;default:console.error("THREE.WebGLState: Invalid blending: ",V);break}else switch(V){case Js:o.blendFuncSeparate(o.SRC_ALPHA,o.ONE_MINUS_SRC_ALPHA,o.ONE,o.ONE_MINUS_SRC_ALPHA);break;case Sv:o.blendFunc(o.SRC_ALPHA,o.ONE);break;case yv:o.blendFuncSeparate(o.ZERO,o.ONE_MINUS_SRC_COLOR,o.ZERO,o.ONE);break;case Mv:o.blendFunc(o.ZERO,o.SRC_COLOR);break;default:console.error("THREE.WebGLState: Invalid blending: ",V);break}z=null,P=null,nt=null,G=null,O.set(0,0,0),F=0,y=V,D=Te}return}Pt=Pt||Ot,Ft=Ft||ft,se=se||vt,(Ot!==x||Pt!==U)&&(o.blendEquationSeparate(At[Ot],At[Pt]),x=Ot,U=Pt),(ft!==z||vt!==P||Ft!==nt||se!==G)&&(o.blendFuncSeparate(pe[ft],pe[vt],pe[Ft],pe[se]),z=ft,P=vt,nt=Ft,G=se),(qe.equals(O)===!1||hn!==F)&&(o.blendColor(qe.r,qe.g,qe.b,hn),O.copy(qe),F=hn),y=V,D=!1}function $e(V,Ot){V.side===xa?Mt(o.CULL_FACE):at(o.CULL_FACE);let ft=V.side===Yn;Ot&&(ft=!ft),ae(ft),V.blending===Js&&V.transparent===!1?X(ur):X(V.blending,V.blendEquation,V.blendSrc,V.blendDst,V.blendEquationAlpha,V.blendSrcAlpha,V.blendDstAlpha,V.blendColor,V.blendAlpha,V.premultipliedAlpha),h.setFunc(V.depthFunc),h.setTest(V.depthTest),h.setMask(V.depthWrite),f.setMask(V.colorWrite);const vt=V.stencilWrite;d.setTest(vt),vt&&(d.setMask(V.stencilWriteMask),d.setFunc(V.stencilFunc,V.stencilRef,V.stencilFuncMask),d.setOp(V.stencilFail,V.stencilZFail,V.stencilZPass)),he(V.polygonOffset,V.polygonOffsetFactor,V.polygonOffsetUnits),V.alphaToCoverage===!0?at(o.SAMPLE_ALPHA_TO_COVERAGE):Mt(o.SAMPLE_ALPHA_TO_COVERAGE)}function ae(V){w!==V&&(V?o.frontFace(o.CW):o.frontFace(o.CCW),w=V)}function Jt(V){V!==qE?(at(o.CULL_FACE),V!==B&&(V===xv?o.cullFace(o.BACK):V===YE?o.cullFace(o.FRONT):o.cullFace(o.FRONT_AND_BACK))):Mt(o.CULL_FACE),B=V}function Rt(V){V!==ut&&(q&&o.lineWidth(V),ut=V)}function he(V,Ot,ft){V?(at(o.POLYGON_OFFSET_FILL),(ct!==Ot||gt!==ft)&&(o.polygonOffset(Ot,ft),ct=Ot,gt=ft)):Mt(o.POLYGON_OFFSET_FILL)}function Vt(V){V?at(o.SCISSOR_TEST):Mt(o.SCISSOR_TEST)}function N(V){V===void 0&&(V=o.TEXTURE0+st-1),St!==V&&(o.activeTexture(V),St=V)}function T(V,Ot,ft){ft===void 0&&(St===null?ft=o.TEXTURE0+st-1:ft=St);let vt=yt[ft];vt===void 0&&(vt={type:void 0,texture:void 0},yt[ft]=vt),(vt.type!==V||vt.texture!==Ot)&&(St!==ft&&(o.activeTexture(ft),St=ft),o.bindTexture(V,Ot||tt[V]),vt.type=V,vt.texture=Ot)}function J(){const V=yt[St];V!==void 0&&V.type!==void 0&&(o.bindTexture(V.type,null),V.type=void 0,V.texture=void 0)}function pt(){try{o.compressedTexImage2D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function xt(){try{o.compressedTexImage3D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function mt(){try{o.texSubImage2D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function Zt(){try{o.texSubImage3D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function Lt(){try{o.compressedTexSubImage2D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function It(){try{o.compressedTexSubImage3D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function ve(){try{o.texStorage2D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function Tt(){try{o.texStorage3D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function Xt(){try{o.texImage2D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function te(){try{o.texImage3D.apply(o,arguments)}catch(V){console.error("THREE.WebGLState:",V)}}function ie(V){Dt.equals(V)===!1&&(o.scissor(V.x,V.y,V.z,V.w),Dt.copy(V))}function kt(V){A.equals(V)===!1&&(o.viewport(V.x,V.y,V.z,V.w),A.copy(V))}function _e(V,Ot){let ft=_.get(Ot);ft===void 0&&(ft=new WeakMap,_.set(Ot,ft));let vt=ft.get(V);vt===void 0&&(vt=o.getUniformBlockIndex(Ot,V.name),ft.set(V,vt))}function le(V,Ot){const vt=_.get(Ot).get(V);p.get(Ot)!==vt&&(o.uniformBlockBinding(Ot,vt,V.__bindingPointIndex),p.set(Ot,vt))}function Ie(){o.disable(o.BLEND),o.disable(o.CULL_FACE),o.disable(o.DEPTH_TEST),o.disable(o.POLYGON_OFFSET_FILL),o.disable(o.SCISSOR_TEST),o.disable(o.STENCIL_TEST),o.disable(o.SAMPLE_ALPHA_TO_COVERAGE),o.blendEquation(o.FUNC_ADD),o.blendFunc(o.ONE,o.ZERO),o.blendFuncSeparate(o.ONE,o.ZERO,o.ONE,o.ZERO),o.blendColor(0,0,0,0),o.colorMask(!0,!0,!0,!0),o.clearColor(0,0,0,0),o.depthMask(!0),o.depthFunc(o.LESS),h.setReversed(!1),o.clearDepth(1),o.stencilMask(4294967295),o.stencilFunc(o.ALWAYS,0,4294967295),o.stencilOp(o.KEEP,o.KEEP,o.KEEP),o.clearStencil(0),o.cullFace(o.BACK),o.frontFace(o.CCW),o.polygonOffset(0,0),o.activeTexture(o.TEXTURE0),o.bindFramebuffer(o.FRAMEBUFFER,null),o.bindFramebuffer(o.DRAW_FRAMEBUFFER,null),o.bindFramebuffer(o.READ_FRAMEBUFFER,null),o.useProgram(null),o.lineWidth(1),o.scissor(0,0,o.canvas.width,o.canvas.height),o.viewport(0,0,o.canvas.width,o.canvas.height),v={},St=null,yt={},g={},S=new WeakMap,M=[],b=null,C=!1,y=null,x=null,z=null,P=null,U=null,nt=null,G=null,O=new Ee(0,0,0),F=0,D=!1,w=null,B=null,ut=null,ct=null,gt=null,Dt.set(0,0,o.canvas.width,o.canvas.height),A.set(0,0,o.canvas.width,o.canvas.height),f.reset(),h.reset(),d.reset()}return{buffers:{color:f,depth:h,stencil:d},enable:at,disable:Mt,bindFramebuffer:Ct,drawBuffers:Ut,useProgram:Et,setBlending:X,setMaterial:$e,setFlipSided:ae,setCullFace:Jt,setLineWidth:Rt,setPolygonOffset:he,setScissorTest:Vt,activeTexture:N,bindTexture:T,unbindTexture:J,compressedTexImage2D:pt,compressedTexImage3D:xt,texImage2D:Xt,texImage3D:te,updateUBOMapping:_e,uniformBlockBinding:le,texStorage2D:ve,texStorage3D:Tt,texSubImage2D:mt,texSubImage3D:Zt,compressedTexSubImage2D:Lt,compressedTexSubImage3D:It,scissor:ie,viewport:kt,reset:Ie}}function gx(o,e,i,s){const l=LC(s);switch(i){case Fx:return o*e;case Gx:return o*e;case Vx:return o*e*2;case kx:return o*e/l.components*l.byteLength;case Vp:return o*e/l.components*l.byteLength;case Xx:return o*e*2/l.components*l.byteLength;case kp:return o*e*2/l.components*l.byteLength;case Hx:return o*e*3/l.components*l.byteLength;case Ni:return o*e*4/l.components*l.byteLength;case Xp:return o*e*4/l.components*l.byteLength;case _u:case vu:return Math.floor((o+3)/4)*Math.floor((e+3)/4)*8;case xu:case Su:return Math.floor((o+3)/4)*Math.floor((e+3)/4)*16;case cp:case fp:return Math.max(o,16)*Math.max(e,8)/4;case lp:case up:return Math.max(o,8)*Math.max(e,8)/2;case hp:case dp:return Math.floor((o+3)/4)*Math.floor((e+3)/4)*8;case pp:return Math.floor((o+3)/4)*Math.floor((e+3)/4)*16;case mp:return Math.floor((o+3)/4)*Math.floor((e+3)/4)*16;case gp:return Math.floor((o+4)/5)*Math.floor((e+3)/4)*16;case _p:return Math.floor((o+4)/5)*Math.floor((e+4)/5)*16;case vp:return Math.floor((o+5)/6)*Math.floor((e+4)/5)*16;case xp:return Math.floor((o+5)/6)*Math.floor((e+5)/6)*16;case Sp:return Math.floor((o+7)/8)*Math.floor((e+4)/5)*16;case yp:return Math.floor((o+7)/8)*Math.floor((e+5)/6)*16;case Mp:return Math.floor((o+7)/8)*Math.floor((e+7)/8)*16;case Ep:return Math.floor((o+9)/10)*Math.floor((e+4)/5)*16;case Tp:return Math.floor((o+9)/10)*Math.floor((e+5)/6)*16;case bp:return Math.floor((o+9)/10)*Math.floor((e+7)/8)*16;case Ap:return Math.floor((o+9)/10)*Math.floor((e+9)/10)*16;case Rp:return Math.floor((o+11)/12)*Math.floor((e+9)/10)*16;case Cp:return Math.floor((o+11)/12)*Math.floor((e+11)/12)*16;case yu:case wp:case Dp:return Math.ceil(o/4)*Math.ceil(e/4)*16;case qx:case Up:return Math.ceil(o/4)*Math.ceil(e/4)*8;case Np:case Lp:return Math.ceil(o/4)*Math.ceil(e/4)*16}throw new Error(`Unable to determine texture byte length for ${i} format.`)}function LC(o){switch(o){case Ta:case zx:return{byteLength:1,components:1};case pl:case Ix:case ml:return{byteLength:2,components:1};case Hp:case Gp:return{byteLength:2,components:4};case Zr:case Fp:case Sa:return{byteLength:4,components:1};case Bx:return{byteLength:4,components:3}}throw new Error(`Unknown texture type ${o}.`)}function OC(o,e,i,s,l,f,h){const d=e.has("WEBGL_multisampled_render_to_texture")?e.get("WEBGL_multisampled_render_to_texture"):null,p=typeof navigator>"u"?!1:/OculusBrowser/g.test(navigator.userAgent),_=new Ue,v=new WeakMap;let g;const S=new WeakMap;let M=!1;try{M=typeof OffscreenCanvas<"u"&&new OffscreenCanvas(1,1).getContext("2d")!==null}catch{}function b(N,T){return M?new OffscreenCanvas(N,T):Tu("canvas")}function C(N,T,J){let pt=1;const xt=Vt(N);if((xt.width>J||xt.height>J)&&(pt=J/Math.max(xt.width,xt.height)),pt<1)if(typeof HTMLImageElement<"u"&&N instanceof HTMLImageElement||typeof HTMLCanvasElement<"u"&&N instanceof HTMLCanvasElement||typeof ImageBitmap<"u"&&N instanceof ImageBitmap||typeof VideoFrame<"u"&&N instanceof VideoFrame){const mt=Math.floor(pt*xt.width),Zt=Math.floor(pt*xt.height);g===void 0&&(g=b(mt,Zt));const Lt=T?b(mt,Zt):g;return Lt.width=mt,Lt.height=Zt,Lt.getContext("2d").drawImage(N,0,0,mt,Zt),console.warn("THREE.WebGLRenderer: Texture has been resized from ("+xt.width+"x"+xt.height+") to ("+mt+"x"+Zt+")."),Lt}else return"data"in N&&console.warn("THREE.WebGLRenderer: Image in DataTexture is too big ("+xt.width+"x"+xt.height+")."),N;return N}function y(N){return N.generateMipmaps}function x(N){o.generateMipmap(N)}function z(N){return N.isWebGLCubeRenderTarget?o.TEXTURE_CUBE_MAP:N.isWebGL3DRenderTarget?o.TEXTURE_3D:N.isWebGLArrayRenderTarget||N.isCompressedArrayTexture?o.TEXTURE_2D_ARRAY:o.TEXTURE_2D}function P(N,T,J,pt,xt=!1){if(N!==null){if(o[N]!==void 0)return o[N];console.warn("THREE.WebGLRenderer: Attempt to use non-existing WebGL internal format '"+N+"'")}let mt=T;if(T===o.RED&&(J===o.FLOAT&&(mt=o.R32F),J===o.HALF_FLOAT&&(mt=o.R16F),J===o.UNSIGNED_BYTE&&(mt=o.R8)),T===o.RED_INTEGER&&(J===o.UNSIGNED_BYTE&&(mt=o.R8UI),J===o.UNSIGNED_SHORT&&(mt=o.R16UI),J===o.UNSIGNED_INT&&(mt=o.R32UI),J===o.BYTE&&(mt=o.R8I),J===o.SHORT&&(mt=o.R16I),J===o.INT&&(mt=o.R32I)),T===o.RG&&(J===o.FLOAT&&(mt=o.RG32F),J===o.HALF_FLOAT&&(mt=o.RG16F),J===o.UNSIGNED_BYTE&&(mt=o.RG8)),T===o.RG_INTEGER&&(J===o.UNSIGNED_BYTE&&(mt=o.RG8UI),J===o.UNSIGNED_SHORT&&(mt=o.RG16UI),J===o.UNSIGNED_INT&&(mt=o.RG32UI),J===o.BYTE&&(mt=o.RG8I),J===o.SHORT&&(mt=o.RG16I),J===o.INT&&(mt=o.RG32I)),T===o.RGB_INTEGER&&(J===o.UNSIGNED_BYTE&&(mt=o.RGB8UI),J===o.UNSIGNED_SHORT&&(mt=o.RGB16UI),J===o.UNSIGNED_INT&&(mt=o.RGB32UI),J===o.BYTE&&(mt=o.RGB8I),J===o.SHORT&&(mt=o.RGB16I),J===o.INT&&(mt=o.RGB32I)),T===o.RGBA_INTEGER&&(J===o.UNSIGNED_BYTE&&(mt=o.RGBA8UI),J===o.UNSIGNED_SHORT&&(mt=o.RGBA16UI),J===o.UNSIGNED_INT&&(mt=o.RGBA32UI),J===o.BYTE&&(mt=o.RGBA8I),J===o.SHORT&&(mt=o.RGBA16I),J===o.INT&&(mt=o.RGBA32I)),T===o.RGB&&J===o.UNSIGNED_INT_5_9_9_9_REV&&(mt=o.RGB9_E5),T===o.RGBA){const Zt=xt?Cu:Ce.getTransfer(pt);J===o.FLOAT&&(mt=o.RGBA32F),J===o.HALF_FLOAT&&(mt=o.RGBA16F),J===o.UNSIGNED_BYTE&&(mt=Zt===Fe?o.SRGB8_ALPHA8:o.RGBA8),J===o.UNSIGNED_SHORT_4_4_4_4&&(mt=o.RGBA4),J===o.UNSIGNED_SHORT_5_5_5_1&&(mt=o.RGB5_A1)}return(mt===o.R16F||mt===o.R32F||mt===o.RG16F||mt===o.RG32F||mt===o.RGBA16F||mt===o.RGBA32F)&&e.get("EXT_color_buffer_float"),mt}function U(N,T){let J;return N?T===null||T===Zr||T===ao?J=o.DEPTH24_STENCIL8:T===Sa?J=o.DEPTH32F_STENCIL8:T===pl&&(J=o.DEPTH24_STENCIL8,console.warn("DepthTexture: 16 bit depth attachment is not supported with stencil. Using 24-bit attachment.")):T===null||T===Zr||T===ao?J=o.DEPTH_COMPONENT24:T===Sa?J=o.DEPTH_COMPONENT32F:T===pl&&(J=o.DEPTH_COMPONENT16),J}function nt(N,T){return y(N)===!0||N.isFramebufferTexture&&N.minFilter!==Oi&&N.minFilter!==ji?Math.log2(Math.max(T.width,T.height))+1:N.mipmaps!==void 0&&N.mipmaps.length>0?N.mipmaps.length:N.isCompressedTexture&&Array.isArray(N.image)?T.mipmaps.length:1}function G(N){const T=N.target;T.removeEventListener("dispose",G),F(T),T.isVideoTexture&&v.delete(T)}function O(N){const T=N.target;T.removeEventListener("dispose",O),w(T)}function F(N){const T=s.get(N);if(T.__webglInit===void 0)return;const J=N.source,pt=S.get(J);if(pt){const xt=pt[T.__cacheKey];xt.usedTimes--,xt.usedTimes===0&&D(N),Object.keys(pt).length===0&&S.delete(J)}s.remove(N)}function D(N){const T=s.get(N);o.deleteTexture(T.__webglTexture);const J=N.source,pt=S.get(J);delete pt[T.__cacheKey],h.memory.textures--}function w(N){const T=s.get(N);if(N.depthTexture&&(N.depthTexture.dispose(),s.remove(N.depthTexture)),N.isWebGLCubeRenderTarget)for(let pt=0;pt<6;pt++){if(Array.isArray(T.__webglFramebuffer[pt]))for(let xt=0;xt<T.__webglFramebuffer[pt].length;xt++)o.deleteFramebuffer(T.__webglFramebuffer[pt][xt]);else o.deleteFramebuffer(T.__webglFramebuffer[pt]);T.__webglDepthbuffer&&o.deleteRenderbuffer(T.__webglDepthbuffer[pt])}else{if(Array.isArray(T.__webglFramebuffer))for(let pt=0;pt<T.__webglFramebuffer.length;pt++)o.deleteFramebuffer(T.__webglFramebuffer[pt]);else o.deleteFramebuffer(T.__webglFramebuffer);if(T.__webglDepthbuffer&&o.deleteRenderbuffer(T.__webglDepthbuffer),T.__webglMultisampledFramebuffer&&o.deleteFramebuffer(T.__webglMultisampledFramebuffer),T.__webglColorRenderbuffer)for(let pt=0;pt<T.__webglColorRenderbuffer.length;pt++)T.__webglColorRenderbuffer[pt]&&o.deleteRenderbuffer(T.__webglColorRenderbuffer[pt]);T.__webglDepthRenderbuffer&&o.deleteRenderbuffer(T.__webglDepthRenderbuffer)}const J=N.textures;for(let pt=0,xt=J.length;pt<xt;pt++){const mt=s.get(J[pt]);mt.__webglTexture&&(o.deleteTexture(mt.__webglTexture),h.memory.textures--),s.remove(J[pt])}s.remove(N)}let B=0;function ut(){B=0}function ct(){const N=B;return N>=l.maxTextures&&console.warn("THREE.WebGLTextures: Trying to use "+N+" texture units while this GPU supports only "+l.maxTextures),B+=1,N}function gt(N){const T=[];return T.push(N.wrapS),T.push(N.wrapT),T.push(N.wrapR||0),T.push(N.magFilter),T.push(N.minFilter),T.push(N.anisotropy),T.push(N.internalFormat),T.push(N.format),T.push(N.type),T.push(N.generateMipmaps),T.push(N.premultiplyAlpha),T.push(N.flipY),T.push(N.unpackAlignment),T.push(N.colorSpace),T.join()}function st(N,T){const J=s.get(N);if(N.isVideoTexture&&Rt(N),N.isRenderTargetTexture===!1&&N.version>0&&J.__version!==N.version){const pt=N.image;if(pt===null)console.warn("THREE.WebGLRenderer: Texture marked for update but no image data found.");else if(pt.complete===!1)console.warn("THREE.WebGLRenderer: Texture marked for update but image is incomplete");else{A(J,N,T);return}}i.bindTexture(o.TEXTURE_2D,J.__webglTexture,o.TEXTURE0+T)}function q(N,T){const J=s.get(N);if(N.version>0&&J.__version!==N.version){A(J,N,T);return}i.bindTexture(o.TEXTURE_2D_ARRAY,J.__webglTexture,o.TEXTURE0+T)}function it(N,T){const J=s.get(N);if(N.version>0&&J.__version!==N.version){A(J,N,T);return}i.bindTexture(o.TEXTURE_3D,J.__webglTexture,o.TEXTURE0+T)}function j(N,T){const J=s.get(N);if(N.version>0&&J.__version!==N.version){H(J,N,T);return}i.bindTexture(o.TEXTURE_CUBE_MAP,J.__webglTexture,o.TEXTURE0+T)}const St={[sp]:o.REPEAT,[Wr]:o.CLAMP_TO_EDGE,[op]:o.MIRRORED_REPEAT},yt={[Oi]:o.NEAREST,[yT]:o.NEAREST_MIPMAP_NEAREST,[Yc]:o.NEAREST_MIPMAP_LINEAR,[ji]:o.LINEAR,[gd]:o.LINEAR_MIPMAP_NEAREST,[jr]:o.LINEAR_MIPMAP_LINEAR},Gt={[bT]:o.NEVER,[UT]:o.ALWAYS,[AT]:o.LESS,[Wx]:o.LEQUAL,[RT]:o.EQUAL,[DT]:o.GEQUAL,[CT]:o.GREATER,[wT]:o.NOTEQUAL};function ne(N,T){if(T.type===Sa&&e.has("OES_texture_float_linear")===!1&&(T.magFilter===ji||T.magFilter===gd||T.magFilter===Yc||T.magFilter===jr||T.minFilter===ji||T.minFilter===gd||T.minFilter===Yc||T.minFilter===jr)&&console.warn("THREE.WebGLRenderer: Unable to use linear filtering with floating point textures. OES_texture_float_linear not supported on this device."),o.texParameteri(N,o.TEXTURE_WRAP_S,St[T.wrapS]),o.texParameteri(N,o.TEXTURE_WRAP_T,St[T.wrapT]),(N===o.TEXTURE_3D||N===o.TEXTURE_2D_ARRAY)&&o.texParameteri(N,o.TEXTURE_WRAP_R,St[T.wrapR]),o.texParameteri(N,o.TEXTURE_MAG_FILTER,yt[T.magFilter]),o.texParameteri(N,o.TEXTURE_MIN_FILTER,yt[T.minFilter]),T.compareFunction&&(o.texParameteri(N,o.TEXTURE_COMPARE_MODE,o.COMPARE_REF_TO_TEXTURE),o.texParameteri(N,o.TEXTURE_COMPARE_FUNC,Gt[T.compareFunction])),e.has("EXT_texture_filter_anisotropic")===!0){if(T.magFilter===Oi||T.minFilter!==Yc&&T.minFilter!==jr||T.type===Sa&&e.has("OES_texture_float_linear")===!1)return;if(T.anisotropy>1||s.get(T).__currentAnisotropy){const J=e.get("EXT_texture_filter_anisotropic");o.texParameterf(N,J.TEXTURE_MAX_ANISOTROPY_EXT,Math.min(T.anisotropy,l.getMaxAnisotropy())),s.get(T).__currentAnisotropy=T.anisotropy}}}function Dt(N,T){let J=!1;N.__webglInit===void 0&&(N.__webglInit=!0,T.addEventListener("dispose",G));const pt=T.source;let xt=S.get(pt);xt===void 0&&(xt={},S.set(pt,xt));const mt=gt(T);if(mt!==N.__cacheKey){xt[mt]===void 0&&(xt[mt]={texture:o.createTexture(),usedTimes:0},h.memory.textures++,J=!0),xt[mt].usedTimes++;const Zt=xt[N.__cacheKey];Zt!==void 0&&(xt[N.__cacheKey].usedTimes--,Zt.usedTimes===0&&D(T)),N.__cacheKey=mt,N.__webglTexture=xt[mt].texture}return J}function A(N,T,J){let pt=o.TEXTURE_2D;(T.isDataArrayTexture||T.isCompressedArrayTexture)&&(pt=o.TEXTURE_2D_ARRAY),T.isData3DTexture&&(pt=o.TEXTURE_3D);const xt=Dt(N,T),mt=T.source;i.bindTexture(pt,N.__webglTexture,o.TEXTURE0+J);const Zt=s.get(mt);if(mt.version!==Zt.__version||xt===!0){i.activeTexture(o.TEXTURE0+J);const Lt=Ce.getPrimaries(Ce.workingColorSpace),It=T.colorSpace===cr?null:Ce.getPrimaries(T.colorSpace),ve=T.colorSpace===cr||Lt===It?o.NONE:o.BROWSER_DEFAULT_WEBGL;o.pixelStorei(o.UNPACK_FLIP_Y_WEBGL,T.flipY),o.pixelStorei(o.UNPACK_PREMULTIPLY_ALPHA_WEBGL,T.premultiplyAlpha),o.pixelStorei(o.UNPACK_ALIGNMENT,T.unpackAlignment),o.pixelStorei(o.UNPACK_COLORSPACE_CONVERSION_WEBGL,ve);let Tt=C(T.image,!1,l.maxTextureSize);Tt=he(T,Tt);const Xt=f.convert(T.format,T.colorSpace),te=f.convert(T.type);let ie=P(T.internalFormat,Xt,te,T.colorSpace,T.isVideoTexture);ne(pt,T);let kt;const _e=T.mipmaps,le=T.isVideoTexture!==!0,Ie=Zt.__version===void 0||xt===!0,V=mt.dataReady,Ot=nt(T,Tt);if(T.isDepthTexture)ie=U(T.format===ro,T.type),Ie&&(le?i.texStorage2D(o.TEXTURE_2D,1,ie,Tt.width,Tt.height):i.texImage2D(o.TEXTURE_2D,0,ie,Tt.width,Tt.height,0,Xt,te,null));else if(T.isDataTexture)if(_e.length>0){le&&Ie&&i.texStorage2D(o.TEXTURE_2D,Ot,ie,_e[0].width,_e[0].height);for(let ft=0,vt=_e.length;ft<vt;ft++)kt=_e[ft],le?V&&i.texSubImage2D(o.TEXTURE_2D,ft,0,0,kt.width,kt.height,Xt,te,kt.data):i.texImage2D(o.TEXTURE_2D,ft,ie,kt.width,kt.height,0,Xt,te,kt.data);T.generateMipmaps=!1}else le?(Ie&&i.texStorage2D(o.TEXTURE_2D,Ot,ie,Tt.width,Tt.height),V&&i.texSubImage2D(o.TEXTURE_2D,0,0,0,Tt.width,Tt.height,Xt,te,Tt.data)):i.texImage2D(o.TEXTURE_2D,0,ie,Tt.width,Tt.height,0,Xt,te,Tt.data);else if(T.isCompressedTexture)if(T.isCompressedArrayTexture){le&&Ie&&i.texStorage3D(o.TEXTURE_2D_ARRAY,Ot,ie,_e[0].width,_e[0].height,Tt.depth);for(let ft=0,vt=_e.length;ft<vt;ft++)if(kt=_e[ft],T.format!==Ni)if(Xt!==null)if(le){if(V)if(T.layerUpdates.size>0){const Pt=gx(kt.width,kt.height,T.format,T.type);for(const Ft of T.layerUpdates){const se=kt.data.subarray(Ft*Pt/kt.data.BYTES_PER_ELEMENT,(Ft+1)*Pt/kt.data.BYTES_PER_ELEMENT);i.compressedTexSubImage3D(o.TEXTURE_2D_ARRAY,ft,0,0,Ft,kt.width,kt.height,1,Xt,se)}T.clearLayerUpdates()}else i.compressedTexSubImage3D(o.TEXTURE_2D_ARRAY,ft,0,0,0,kt.width,kt.height,Tt.depth,Xt,kt.data)}else i.compressedTexImage3D(o.TEXTURE_2D_ARRAY,ft,ie,kt.width,kt.height,Tt.depth,0,kt.data,0,0);else console.warn("THREE.WebGLRenderer: Attempt to load unsupported compressed texture format in .uploadTexture()");else le?V&&i.texSubImage3D(o.TEXTURE_2D_ARRAY,ft,0,0,0,kt.width,kt.height,Tt.depth,Xt,te,kt.data):i.texImage3D(o.TEXTURE_2D_ARRAY,ft,ie,kt.width,kt.height,Tt.depth,0,Xt,te,kt.data)}else{le&&Ie&&i.texStorage2D(o.TEXTURE_2D,Ot,ie,_e[0].width,_e[0].height);for(let ft=0,vt=_e.length;ft<vt;ft++)kt=_e[ft],T.format!==Ni?Xt!==null?le?V&&i.compressedTexSubImage2D(o.TEXTURE_2D,ft,0,0,kt.width,kt.height,Xt,kt.data):i.compressedTexImage2D(o.TEXTURE_2D,ft,ie,kt.width,kt.height,0,kt.data):console.warn("THREE.WebGLRenderer: Attempt to load unsupported compressed texture format in .uploadTexture()"):le?V&&i.texSubImage2D(o.TEXTURE_2D,ft,0,0,kt.width,kt.height,Xt,te,kt.data):i.texImage2D(o.TEXTURE_2D,ft,ie,kt.width,kt.height,0,Xt,te,kt.data)}else if(T.isDataArrayTexture)if(le){if(Ie&&i.texStorage3D(o.TEXTURE_2D_ARRAY,Ot,ie,Tt.width,Tt.height,Tt.depth),V)if(T.layerUpdates.size>0){const ft=gx(Tt.width,Tt.height,T.format,T.type);for(const vt of T.layerUpdates){const Pt=Tt.data.subarray(vt*ft/Tt.data.BYTES_PER_ELEMENT,(vt+1)*ft/Tt.data.BYTES_PER_ELEMENT);i.texSubImage3D(o.TEXTURE_2D_ARRAY,0,0,0,vt,Tt.width,Tt.height,1,Xt,te,Pt)}T.clearLayerUpdates()}else i.texSubImage3D(o.TEXTURE_2D_ARRAY,0,0,0,0,Tt.width,Tt.height,Tt.depth,Xt,te,Tt.data)}else i.texImage3D(o.TEXTURE_2D_ARRAY,0,ie,Tt.width,Tt.height,Tt.depth,0,Xt,te,Tt.data);else if(T.isData3DTexture)le?(Ie&&i.texStorage3D(o.TEXTURE_3D,Ot,ie,Tt.width,Tt.height,Tt.depth),V&&i.texSubImage3D(o.TEXTURE_3D,0,0,0,0,Tt.width,Tt.height,Tt.depth,Xt,te,Tt.data)):i.texImage3D(o.TEXTURE_3D,0,ie,Tt.width,Tt.height,Tt.depth,0,Xt,te,Tt.data);else if(T.isFramebufferTexture){if(Ie)if(le)i.texStorage2D(o.TEXTURE_2D,Ot,ie,Tt.width,Tt.height);else{let ft=Tt.width,vt=Tt.height;for(let Pt=0;Pt<Ot;Pt++)i.texImage2D(o.TEXTURE_2D,Pt,ie,ft,vt,0,Xt,te,null),ft>>=1,vt>>=1}}else if(_e.length>0){if(le&&Ie){const ft=Vt(_e[0]);i.texStorage2D(o.TEXTURE_2D,Ot,ie,ft.width,ft.height)}for(let ft=0,vt=_e.length;ft<vt;ft++)kt=_e[ft],le?V&&i.texSubImage2D(o.TEXTURE_2D,ft,0,0,Xt,te,kt):i.texImage2D(o.TEXTURE_2D,ft,ie,Xt,te,kt);T.generateMipmaps=!1}else if(le){if(Ie){const ft=Vt(Tt);i.texStorage2D(o.TEXTURE_2D,Ot,ie,ft.width,ft.height)}V&&i.texSubImage2D(o.TEXTURE_2D,0,0,0,Xt,te,Tt)}else i.texImage2D(o.TEXTURE_2D,0,ie,Xt,te,Tt);y(T)&&x(pt),Zt.__version=mt.version,T.onUpdate&&T.onUpdate(T)}N.__version=T.version}function H(N,T,J){if(T.image.length!==6)return;const pt=Dt(N,T),xt=T.source;i.bindTexture(o.TEXTURE_CUBE_MAP,N.__webglTexture,o.TEXTURE0+J);const mt=s.get(xt);if(xt.version!==mt.__version||pt===!0){i.activeTexture(o.TEXTURE0+J);const Zt=Ce.getPrimaries(Ce.workingColorSpace),Lt=T.colorSpace===cr?null:Ce.getPrimaries(T.colorSpace),It=T.colorSpace===cr||Zt===Lt?o.NONE:o.BROWSER_DEFAULT_WEBGL;o.pixelStorei(o.UNPACK_FLIP_Y_WEBGL,T.flipY),o.pixelStorei(o.UNPACK_PREMULTIPLY_ALPHA_WEBGL,T.premultiplyAlpha),o.pixelStorei(o.UNPACK_ALIGNMENT,T.unpackAlignment),o.pixelStorei(o.UNPACK_COLORSPACE_CONVERSION_WEBGL,It);const ve=T.isCompressedTexture||T.image[0].isCompressedTexture,Tt=T.image[0]&&T.image[0].isDataTexture,Xt=[];for(let vt=0;vt<6;vt++)!ve&&!Tt?Xt[vt]=C(T.image[vt],!0,l.maxCubemapSize):Xt[vt]=Tt?T.image[vt].image:T.image[vt],Xt[vt]=he(T,Xt[vt]);const te=Xt[0],ie=f.convert(T.format,T.colorSpace),kt=f.convert(T.type),_e=P(T.internalFormat,ie,kt,T.colorSpace),le=T.isVideoTexture!==!0,Ie=mt.__version===void 0||pt===!0,V=xt.dataReady;let Ot=nt(T,te);ne(o.TEXTURE_CUBE_MAP,T);let ft;if(ve){le&&Ie&&i.texStorage2D(o.TEXTURE_CUBE_MAP,Ot,_e,te.width,te.height);for(let vt=0;vt<6;vt++){ft=Xt[vt].mipmaps;for(let Pt=0;Pt<ft.length;Pt++){const Ft=ft[Pt];T.format!==Ni?ie!==null?le?V&&i.compressedTexSubImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,Pt,0,0,Ft.width,Ft.height,ie,Ft.data):i.compressedTexImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,Pt,_e,Ft.width,Ft.height,0,Ft.data):console.warn("THREE.WebGLRenderer: Attempt to load unsupported compressed texture format in .setTextureCube()"):le?V&&i.texSubImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,Pt,0,0,Ft.width,Ft.height,ie,kt,Ft.data):i.texImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,Pt,_e,Ft.width,Ft.height,0,ie,kt,Ft.data)}}}else{if(ft=T.mipmaps,le&&Ie){ft.length>0&&Ot++;const vt=Vt(Xt[0]);i.texStorage2D(o.TEXTURE_CUBE_MAP,Ot,_e,vt.width,vt.height)}for(let vt=0;vt<6;vt++)if(Tt){le?V&&i.texSubImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,0,0,0,Xt[vt].width,Xt[vt].height,ie,kt,Xt[vt].data):i.texImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,0,_e,Xt[vt].width,Xt[vt].height,0,ie,kt,Xt[vt].data);for(let Pt=0;Pt<ft.length;Pt++){const se=ft[Pt].image[vt].image;le?V&&i.texSubImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,Pt+1,0,0,se.width,se.height,ie,kt,se.data):i.texImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,Pt+1,_e,se.width,se.height,0,ie,kt,se.data)}}else{le?V&&i.texSubImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,0,0,0,ie,kt,Xt[vt]):i.texImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,0,_e,ie,kt,Xt[vt]);for(let Pt=0;Pt<ft.length;Pt++){const Ft=ft[Pt];le?V&&i.texSubImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,Pt+1,0,0,ie,kt,Ft.image[vt]):i.texImage2D(o.TEXTURE_CUBE_MAP_POSITIVE_X+vt,Pt+1,_e,ie,kt,Ft.image[vt])}}}y(T)&&x(o.TEXTURE_CUBE_MAP),mt.__version=xt.version,T.onUpdate&&T.onUpdate(T)}N.__version=T.version}function tt(N,T,J,pt,xt,mt){const Zt=f.convert(J.format,J.colorSpace),Lt=f.convert(J.type),It=P(J.internalFormat,Zt,Lt,J.colorSpace),ve=s.get(T),Tt=s.get(J);if(Tt.__renderTarget=T,!ve.__hasExternalTextures){const Xt=Math.max(1,T.width>>mt),te=Math.max(1,T.height>>mt);xt===o.TEXTURE_3D||xt===o.TEXTURE_2D_ARRAY?i.texImage3D(xt,mt,It,Xt,te,T.depth,0,Zt,Lt,null):i.texImage2D(xt,mt,It,Xt,te,0,Zt,Lt,null)}i.bindFramebuffer(o.FRAMEBUFFER,N),Jt(T)?d.framebufferTexture2DMultisampleEXT(o.FRAMEBUFFER,pt,xt,Tt.__webglTexture,0,ae(T)):(xt===o.TEXTURE_2D||xt>=o.TEXTURE_CUBE_MAP_POSITIVE_X&&xt<=o.TEXTURE_CUBE_MAP_NEGATIVE_Z)&&o.framebufferTexture2D(o.FRAMEBUFFER,pt,xt,Tt.__webglTexture,mt),i.bindFramebuffer(o.FRAMEBUFFER,null)}function at(N,T,J){if(o.bindRenderbuffer(o.RENDERBUFFER,N),T.depthBuffer){const pt=T.depthTexture,xt=pt&&pt.isDepthTexture?pt.type:null,mt=U(T.stencilBuffer,xt),Zt=T.stencilBuffer?o.DEPTH_STENCIL_ATTACHMENT:o.DEPTH_ATTACHMENT,Lt=ae(T);Jt(T)?d.renderbufferStorageMultisampleEXT(o.RENDERBUFFER,Lt,mt,T.width,T.height):J?o.renderbufferStorageMultisample(o.RENDERBUFFER,Lt,mt,T.width,T.height):o.renderbufferStorage(o.RENDERBUFFER,mt,T.width,T.height),o.framebufferRenderbuffer(o.FRAMEBUFFER,Zt,o.RENDERBUFFER,N)}else{const pt=T.textures;for(let xt=0;xt<pt.length;xt++){const mt=pt[xt],Zt=f.convert(mt.format,mt.colorSpace),Lt=f.convert(mt.type),It=P(mt.internalFormat,Zt,Lt,mt.colorSpace),ve=ae(T);J&&Jt(T)===!1?o.renderbufferStorageMultisample(o.RENDERBUFFER,ve,It,T.width,T.height):Jt(T)?d.renderbufferStorageMultisampleEXT(o.RENDERBUFFER,ve,It,T.width,T.height):o.renderbufferStorage(o.RENDERBUFFER,It,T.width,T.height)}}o.bindRenderbuffer(o.RENDERBUFFER,null)}function Mt(N,T){if(T&&T.isWebGLCubeRenderTarget)throw new Error("Depth Texture with cube render targets is not supported");if(i.bindFramebuffer(o.FRAMEBUFFER,N),!(T.depthTexture&&T.depthTexture.isDepthTexture))throw new Error("renderTarget.depthTexture must be an instance of THREE.DepthTexture");const pt=s.get(T.depthTexture);pt.__renderTarget=T,(!pt.__webglTexture||T.depthTexture.image.width!==T.width||T.depthTexture.image.height!==T.height)&&(T.depthTexture.image.width=T.width,T.depthTexture.image.height=T.height,T.depthTexture.needsUpdate=!0),st(T.depthTexture,0);const xt=pt.__webglTexture,mt=ae(T);if(T.depthTexture.format===$s)Jt(T)?d.framebufferTexture2DMultisampleEXT(o.FRAMEBUFFER,o.DEPTH_ATTACHMENT,o.TEXTURE_2D,xt,0,mt):o.framebufferTexture2D(o.FRAMEBUFFER,o.DEPTH_ATTACHMENT,o.TEXTURE_2D,xt,0);else if(T.depthTexture.format===ro)Jt(T)?d.framebufferTexture2DMultisampleEXT(o.FRAMEBUFFER,o.DEPTH_STENCIL_ATTACHMENT,o.TEXTURE_2D,xt,0,mt):o.framebufferTexture2D(o.FRAMEBUFFER,o.DEPTH_STENCIL_ATTACHMENT,o.TEXTURE_2D,xt,0);else throw new Error("Unknown depthTexture format")}function Ct(N){const T=s.get(N),J=N.isWebGLCubeRenderTarget===!0;if(T.__boundDepthTexture!==N.depthTexture){const pt=N.depthTexture;if(T.__depthDisposeCallback&&T.__depthDisposeCallback(),pt){const xt=()=>{delete T.__boundDepthTexture,delete T.__depthDisposeCallback,pt.removeEventListener("dispose",xt)};pt.addEventListener("dispose",xt),T.__depthDisposeCallback=xt}T.__boundDepthTexture=pt}if(N.depthTexture&&!T.__autoAllocateDepthBuffer){if(J)throw new Error("target.depthTexture not supported in Cube render targets");Mt(T.__webglFramebuffer,N)}else if(J){T.__webglDepthbuffer=[];for(let pt=0;pt<6;pt++)if(i.bindFramebuffer(o.FRAMEBUFFER,T.__webglFramebuffer[pt]),T.__webglDepthbuffer[pt]===void 0)T.__webglDepthbuffer[pt]=o.createRenderbuffer(),at(T.__webglDepthbuffer[pt],N,!1);else{const xt=N.stencilBuffer?o.DEPTH_STENCIL_ATTACHMENT:o.DEPTH_ATTACHMENT,mt=T.__webglDepthbuffer[pt];o.bindRenderbuffer(o.RENDERBUFFER,mt),o.framebufferRenderbuffer(o.FRAMEBUFFER,xt,o.RENDERBUFFER,mt)}}else if(i.bindFramebuffer(o.FRAMEBUFFER,T.__webglFramebuffer),T.__webglDepthbuffer===void 0)T.__webglDepthbuffer=o.createRenderbuffer(),at(T.__webglDepthbuffer,N,!1);else{const pt=N.stencilBuffer?o.DEPTH_STENCIL_ATTACHMENT:o.DEPTH_ATTACHMENT,xt=T.__webglDepthbuffer;o.bindRenderbuffer(o.RENDERBUFFER,xt),o.framebufferRenderbuffer(o.FRAMEBUFFER,pt,o.RENDERBUFFER,xt)}i.bindFramebuffer(o.FRAMEBUFFER,null)}function Ut(N,T,J){const pt=s.get(N);T!==void 0&&tt(pt.__webglFramebuffer,N,N.texture,o.COLOR_ATTACHMENT0,o.TEXTURE_2D,0),J!==void 0&&Ct(N)}function Et(N){const T=N.texture,J=s.get(N),pt=s.get(T);N.addEventListener("dispose",O);const xt=N.textures,mt=N.isWebGLCubeRenderTarget===!0,Zt=xt.length>1;if(Zt||(pt.__webglTexture===void 0&&(pt.__webglTexture=o.createTexture()),pt.__version=T.version,h.memory.textures++),mt){J.__webglFramebuffer=[];for(let Lt=0;Lt<6;Lt++)if(T.mipmaps&&T.mipmaps.length>0){J.__webglFramebuffer[Lt]=[];for(let It=0;It<T.mipmaps.length;It++)J.__webglFramebuffer[Lt][It]=o.createFramebuffer()}else J.__webglFramebuffer[Lt]=o.createFramebuffer()}else{if(T.mipmaps&&T.mipmaps.length>0){J.__webglFramebuffer=[];for(let Lt=0;Lt<T.mipmaps.length;Lt++)J.__webglFramebuffer[Lt]=o.createFramebuffer()}else J.__webglFramebuffer=o.createFramebuffer();if(Zt)for(let Lt=0,It=xt.length;Lt<It;Lt++){const ve=s.get(xt[Lt]);ve.__webglTexture===void 0&&(ve.__webglTexture=o.createTexture(),h.memory.textures++)}if(N.samples>0&&Jt(N)===!1){J.__webglMultisampledFramebuffer=o.createFramebuffer(),J.__webglColorRenderbuffer=[],i.bindFramebuffer(o.FRAMEBUFFER,J.__webglMultisampledFramebuffer);for(let Lt=0;Lt<xt.length;Lt++){const It=xt[Lt];J.__webglColorRenderbuffer[Lt]=o.createRenderbuffer(),o.bindRenderbuffer(o.RENDERBUFFER,J.__webglColorRenderbuffer[Lt]);const ve=f.convert(It.format,It.colorSpace),Tt=f.convert(It.type),Xt=P(It.internalFormat,ve,Tt,It.colorSpace,N.isXRRenderTarget===!0),te=ae(N);o.renderbufferStorageMultisample(o.RENDERBUFFER,te,Xt,N.width,N.height),o.framebufferRenderbuffer(o.FRAMEBUFFER,o.COLOR_ATTACHMENT0+Lt,o.RENDERBUFFER,J.__webglColorRenderbuffer[Lt])}o.bindRenderbuffer(o.RENDERBUFFER,null),N.depthBuffer&&(J.__webglDepthRenderbuffer=o.createRenderbuffer(),at(J.__webglDepthRenderbuffer,N,!0)),i.bindFramebuffer(o.FRAMEBUFFER,null)}}if(mt){i.bindTexture(o.TEXTURE_CUBE_MAP,pt.__webglTexture),ne(o.TEXTURE_CUBE_MAP,T);for(let Lt=0;Lt<6;Lt++)if(T.mipmaps&&T.mipmaps.length>0)for(let It=0;It<T.mipmaps.length;It++)tt(J.__webglFramebuffer[Lt][It],N,T,o.COLOR_ATTACHMENT0,o.TEXTURE_CUBE_MAP_POSITIVE_X+Lt,It);else tt(J.__webglFramebuffer[Lt],N,T,o.COLOR_ATTACHMENT0,o.TEXTURE_CUBE_MAP_POSITIVE_X+Lt,0);y(T)&&x(o.TEXTURE_CUBE_MAP),i.unbindTexture()}else if(Zt){for(let Lt=0,It=xt.length;Lt<It;Lt++){const ve=xt[Lt],Tt=s.get(ve);i.bindTexture(o.TEXTURE_2D,Tt.__webglTexture),ne(o.TEXTURE_2D,ve),tt(J.__webglFramebuffer,N,ve,o.COLOR_ATTACHMENT0+Lt,o.TEXTURE_2D,0),y(ve)&&x(o.TEXTURE_2D)}i.unbindTexture()}else{let Lt=o.TEXTURE_2D;if((N.isWebGL3DRenderTarget||N.isWebGLArrayRenderTarget)&&(Lt=N.isWebGL3DRenderTarget?o.TEXTURE_3D:o.TEXTURE_2D_ARRAY),i.bindTexture(Lt,pt.__webglTexture),ne(Lt,T),T.mipmaps&&T.mipmaps.length>0)for(let It=0;It<T.mipmaps.length;It++)tt(J.__webglFramebuffer[It],N,T,o.COLOR_ATTACHMENT0,Lt,It);else tt(J.__webglFramebuffer,N,T,o.COLOR_ATTACHMENT0,Lt,0);y(T)&&x(Lt),i.unbindTexture()}N.depthBuffer&&Ct(N)}function At(N){const T=N.textures;for(let J=0,pt=T.length;J<pt;J++){const xt=T[J];if(y(xt)){const mt=z(N),Zt=s.get(xt).__webglTexture;i.bindTexture(mt,Zt),x(mt),i.unbindTexture()}}}const pe=[],X=[];function $e(N){if(N.samples>0){if(Jt(N)===!1){const T=N.textures,J=N.width,pt=N.height;let xt=o.COLOR_BUFFER_BIT;const mt=N.stencilBuffer?o.DEPTH_STENCIL_ATTACHMENT:o.DEPTH_ATTACHMENT,Zt=s.get(N),Lt=T.length>1;if(Lt)for(let It=0;It<T.length;It++)i.bindFramebuffer(o.FRAMEBUFFER,Zt.__webglMultisampledFramebuffer),o.framebufferRenderbuffer(o.FRAMEBUFFER,o.COLOR_ATTACHMENT0+It,o.RENDERBUFFER,null),i.bindFramebuffer(o.FRAMEBUFFER,Zt.__webglFramebuffer),o.framebufferTexture2D(o.DRAW_FRAMEBUFFER,o.COLOR_ATTACHMENT0+It,o.TEXTURE_2D,null,0);i.bindFramebuffer(o.READ_FRAMEBUFFER,Zt.__webglMultisampledFramebuffer),i.bindFramebuffer(o.DRAW_FRAMEBUFFER,Zt.__webglFramebuffer);for(let It=0;It<T.length;It++){if(N.resolveDepthBuffer&&(N.depthBuffer&&(xt|=o.DEPTH_BUFFER_BIT),N.stencilBuffer&&N.resolveStencilBuffer&&(xt|=o.STENCIL_BUFFER_BIT)),Lt){o.framebufferRenderbuffer(o.READ_FRAMEBUFFER,o.COLOR_ATTACHMENT0,o.RENDERBUFFER,Zt.__webglColorRenderbuffer[It]);const ve=s.get(T[It]).__webglTexture;o.framebufferTexture2D(o.DRAW_FRAMEBUFFER,o.COLOR_ATTACHMENT0,o.TEXTURE_2D,ve,0)}o.blitFramebuffer(0,0,J,pt,0,0,J,pt,xt,o.NEAREST),p===!0&&(pe.length=0,X.length=0,pe.push(o.COLOR_ATTACHMENT0+It),N.depthBuffer&&N.resolveDepthBuffer===!1&&(pe.push(mt),X.push(mt),o.invalidateFramebuffer(o.DRAW_FRAMEBUFFER,X)),o.invalidateFramebuffer(o.READ_FRAMEBUFFER,pe))}if(i.bindFramebuffer(o.READ_FRAMEBUFFER,null),i.bindFramebuffer(o.DRAW_FRAMEBUFFER,null),Lt)for(let It=0;It<T.length;It++){i.bindFramebuffer(o.FRAMEBUFFER,Zt.__webglMultisampledFramebuffer),o.framebufferRenderbuffer(o.FRAMEBUFFER,o.COLOR_ATTACHMENT0+It,o.RENDERBUFFER,Zt.__webglColorRenderbuffer[It]);const ve=s.get(T[It]).__webglTexture;i.bindFramebuffer(o.FRAMEBUFFER,Zt.__webglFramebuffer),o.framebufferTexture2D(o.DRAW_FRAMEBUFFER,o.COLOR_ATTACHMENT0+It,o.TEXTURE_2D,ve,0)}i.bindFramebuffer(o.DRAW_FRAMEBUFFER,Zt.__webglMultisampledFramebuffer)}else if(N.depthBuffer&&N.resolveDepthBuffer===!1&&p){const T=N.stencilBuffer?o.DEPTH_STENCIL_ATTACHMENT:o.DEPTH_ATTACHMENT;o.invalidateFramebuffer(o.DRAW_FRAMEBUFFER,[T])}}}function ae(N){return Math.min(l.maxSamples,N.samples)}function Jt(N){const T=s.get(N);return N.samples>0&&e.has("WEBGL_multisampled_render_to_texture")===!0&&T.__useRenderToTexture!==!1}function Rt(N){const T=h.render.frame;v.get(N)!==T&&(v.set(N,T),N.update())}function he(N,T){const J=N.colorSpace,pt=N.format,xt=N.type;return N.isCompressedTexture===!0||N.isVideoTexture===!0||J!==oo&&J!==cr&&(Ce.getTransfer(J)===Fe?(pt!==Ni||xt!==Ta)&&console.warn("THREE.WebGLTextures: sRGB encoded textures have to use RGBAFormat and UnsignedByteType."):console.error("THREE.WebGLTextures: Unsupported texture color space:",J)),T}function Vt(N){return typeof HTMLImageElement<"u"&&N instanceof HTMLImageElement?(_.width=N.naturalWidth||N.width,_.height=N.naturalHeight||N.height):typeof VideoFrame<"u"&&N instanceof VideoFrame?(_.width=N.displayWidth,_.height=N.displayHeight):(_.width=N.width,_.height=N.height),_}this.allocateTextureUnit=ct,this.resetTextureUnits=ut,this.setTexture2D=st,this.setTexture2DArray=q,this.setTexture3D=it,this.setTextureCube=j,this.rebindTextures=Ut,this.setupRenderTarget=Et,this.updateRenderTargetMipmap=At,this.updateMultisampleRenderTarget=$e,this.setupDepthRenderbuffer=Ct,this.setupFrameBufferTexture=tt,this.useMultisampledRTT=Jt}function PC(o,e){function i(s,l=cr){let f;const h=Ce.getTransfer(l);if(s===Ta)return o.UNSIGNED_BYTE;if(s===Hp)return o.UNSIGNED_SHORT_4_4_4_4;if(s===Gp)return o.UNSIGNED_SHORT_5_5_5_1;if(s===Bx)return o.UNSIGNED_INT_5_9_9_9_REV;if(s===zx)return o.BYTE;if(s===Ix)return o.SHORT;if(s===pl)return o.UNSIGNED_SHORT;if(s===Fp)return o.INT;if(s===Zr)return o.UNSIGNED_INT;if(s===Sa)return o.FLOAT;if(s===ml)return o.HALF_FLOAT;if(s===Fx)return o.ALPHA;if(s===Hx)return o.RGB;if(s===Ni)return o.RGBA;if(s===Gx)return o.LUMINANCE;if(s===Vx)return o.LUMINANCE_ALPHA;if(s===$s)return o.DEPTH_COMPONENT;if(s===ro)return o.DEPTH_STENCIL;if(s===kx)return o.RED;if(s===Vp)return o.RED_INTEGER;if(s===Xx)return o.RG;if(s===kp)return o.RG_INTEGER;if(s===Xp)return o.RGBA_INTEGER;if(s===_u||s===vu||s===xu||s===Su)if(h===Fe)if(f=e.get("WEBGL_compressed_texture_s3tc_srgb"),f!==null){if(s===_u)return f.COMPRESSED_SRGB_S3TC_DXT1_EXT;if(s===vu)return f.COMPRESSED_SRGB_ALPHA_S3TC_DXT1_EXT;if(s===xu)return f.COMPRESSED_SRGB_ALPHA_S3TC_DXT3_EXT;if(s===Su)return f.COMPRESSED_SRGB_ALPHA_S3TC_DXT5_EXT}else return null;else if(f=e.get("WEBGL_compressed_texture_s3tc"),f!==null){if(s===_u)return f.COMPRESSED_RGB_S3TC_DXT1_EXT;if(s===vu)return f.COMPRESSED_RGBA_S3TC_DXT1_EXT;if(s===xu)return f.COMPRESSED_RGBA_S3TC_DXT3_EXT;if(s===Su)return f.COMPRESSED_RGBA_S3TC_DXT5_EXT}else return null;if(s===lp||s===cp||s===up||s===fp)if(f=e.get("WEBGL_compressed_texture_pvrtc"),f!==null){if(s===lp)return f.COMPRESSED_RGB_PVRTC_4BPPV1_IMG;if(s===cp)return f.COMPRESSED_RGB_PVRTC_2BPPV1_IMG;if(s===up)return f.COMPRESSED_RGBA_PVRTC_4BPPV1_IMG;if(s===fp)return f.COMPRESSED_RGBA_PVRTC_2BPPV1_IMG}else return null;if(s===hp||s===dp||s===pp)if(f=e.get("WEBGL_compressed_texture_etc"),f!==null){if(s===hp||s===dp)return h===Fe?f.COMPRESSED_SRGB8_ETC2:f.COMPRESSED_RGB8_ETC2;if(s===pp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ETC2_EAC:f.COMPRESSED_RGBA8_ETC2_EAC}else return null;if(s===mp||s===gp||s===_p||s===vp||s===xp||s===Sp||s===yp||s===Mp||s===Ep||s===Tp||s===bp||s===Ap||s===Rp||s===Cp)if(f=e.get("WEBGL_compressed_texture_astc"),f!==null){if(s===mp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_4x4_KHR:f.COMPRESSED_RGBA_ASTC_4x4_KHR;if(s===gp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_5x4_KHR:f.COMPRESSED_RGBA_ASTC_5x4_KHR;if(s===_p)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_5x5_KHR:f.COMPRESSED_RGBA_ASTC_5x5_KHR;if(s===vp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_6x5_KHR:f.COMPRESSED_RGBA_ASTC_6x5_KHR;if(s===xp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_6x6_KHR:f.COMPRESSED_RGBA_ASTC_6x6_KHR;if(s===Sp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_8x5_KHR:f.COMPRESSED_RGBA_ASTC_8x5_KHR;if(s===yp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_8x6_KHR:f.COMPRESSED_RGBA_ASTC_8x6_KHR;if(s===Mp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_8x8_KHR:f.COMPRESSED_RGBA_ASTC_8x8_KHR;if(s===Ep)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_10x5_KHR:f.COMPRESSED_RGBA_ASTC_10x5_KHR;if(s===Tp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_10x6_KHR:f.COMPRESSED_RGBA_ASTC_10x6_KHR;if(s===bp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_10x8_KHR:f.COMPRESSED_RGBA_ASTC_10x8_KHR;if(s===Ap)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_10x10_KHR:f.COMPRESSED_RGBA_ASTC_10x10_KHR;if(s===Rp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_12x10_KHR:f.COMPRESSED_RGBA_ASTC_12x10_KHR;if(s===Cp)return h===Fe?f.COMPRESSED_SRGB8_ALPHA8_ASTC_12x12_KHR:f.COMPRESSED_RGBA_ASTC_12x12_KHR}else return null;if(s===yu||s===wp||s===Dp)if(f=e.get("EXT_texture_compression_bptc"),f!==null){if(s===yu)return h===Fe?f.COMPRESSED_SRGB_ALPHA_BPTC_UNORM_EXT:f.COMPRESSED_RGBA_BPTC_UNORM_EXT;if(s===wp)return f.COMPRESSED_RGB_BPTC_SIGNED_FLOAT_EXT;if(s===Dp)return f.COMPRESSED_RGB_BPTC_UNSIGNED_FLOAT_EXT}else return null;if(s===qx||s===Up||s===Np||s===Lp)if(f=e.get("EXT_texture_compression_rgtc"),f!==null){if(s===yu)return f.COMPRESSED_RED_RGTC1_EXT;if(s===Up)return f.COMPRESSED_SIGNED_RED_RGTC1_EXT;if(s===Np)return f.COMPRESSED_RED_GREEN_RGTC2_EXT;if(s===Lp)return f.COMPRESSED_SIGNED_RED_GREEN_RGTC2_EXT}else return null;return s===ao?o.UNSIGNED_INT_24_8:o[s]!==void 0?o[s]:null}return{convert:i}}class zC extends Si{constructor(e=[]){super(),this.isArrayCamera=!0,this.cameras=e}}class du extends Tn{constructor(){super(),this.isGroup=!0,this.type="Group"}}const IC={type:"move"};class qd{constructor(){this._targetRay=null,this._grip=null,this._hand=null}getHandSpace(){return this._hand===null&&(this._hand=new du,this._hand.matrixAutoUpdate=!1,this._hand.visible=!1,this._hand.joints={},this._hand.inputState={pinching:!1}),this._hand}getTargetRaySpace(){return this._targetRay===null&&(this._targetRay=new du,this._targetRay.matrixAutoUpdate=!1,this._targetRay.visible=!1,this._targetRay.hasLinearVelocity=!1,this._targetRay.linearVelocity=new rt,this._targetRay.hasAngularVelocity=!1,this._targetRay.angularVelocity=new rt),this._targetRay}getGripSpace(){return this._grip===null&&(this._grip=new du,this._grip.matrixAutoUpdate=!1,this._grip.visible=!1,this._grip.hasLinearVelocity=!1,this._grip.linearVelocity=new rt,this._grip.hasAngularVelocity=!1,this._grip.angularVelocity=new rt),this._grip}dispatchEvent(e){return this._targetRay!==null&&this._targetRay.dispatchEvent(e),this._grip!==null&&this._grip.dispatchEvent(e),this._hand!==null&&this._hand.dispatchEvent(e),this}connect(e){if(e&&e.hand){const i=this._hand;if(i)for(const s of e.hand.values())this._getHandJoint(i,s)}return this.dispatchEvent({type:"connected",data:e}),this}disconnect(e){return this.dispatchEvent({type:"disconnected",data:e}),this._targetRay!==null&&(this._targetRay.visible=!1),this._grip!==null&&(this._grip.visible=!1),this._hand!==null&&(this._hand.visible=!1),this}update(e,i,s){let l=null,f=null,h=null;const d=this._targetRay,p=this._grip,_=this._hand;if(e&&i.session.visibilityState!=="visible-blurred"){if(_&&e.hand){h=!0;for(const C of e.hand.values()){const y=i.getJointPose(C,s),x=this._getHandJoint(_,C);y!==null&&(x.matrix.fromArray(y.transform.matrix),x.matrix.decompose(x.position,x.rotation,x.scale),x.matrixWorldNeedsUpdate=!0,x.jointRadius=y.radius),x.visible=y!==null}const v=_.joints["index-finger-tip"],g=_.joints["thumb-tip"],S=v.position.distanceTo(g.position),M=.02,b=.005;_.inputState.pinching&&S>M+b?(_.inputState.pinching=!1,this.dispatchEvent({type:"pinchend",handedness:e.handedness,target:this})):!_.inputState.pinching&&S<=M-b&&(_.inputState.pinching=!0,this.dispatchEvent({type:"pinchstart",handedness:e.handedness,target:this}))}else p!==null&&e.gripSpace&&(f=i.getPose(e.gripSpace,s),f!==null&&(p.matrix.fromArray(f.transform.matrix),p.matrix.decompose(p.position,p.rotation,p.scale),p.matrixWorldNeedsUpdate=!0,f.linearVelocity?(p.hasLinearVelocity=!0,p.linearVelocity.copy(f.linearVelocity)):p.hasLinearVelocity=!1,f.angularVelocity?(p.hasAngularVelocity=!0,p.angularVelocity.copy(f.angularVelocity)):p.hasAngularVelocity=!1));d!==null&&(l=i.getPose(e.targetRaySpace,s),l===null&&f!==null&&(l=f),l!==null&&(d.matrix.fromArray(l.transform.matrix),d.matrix.decompose(d.position,d.rotation,d.scale),d.matrixWorldNeedsUpdate=!0,l.linearVelocity?(d.hasLinearVelocity=!0,d.linearVelocity.copy(l.linearVelocity)):d.hasLinearVelocity=!1,l.angularVelocity?(d.hasAngularVelocity=!0,d.angularVelocity.copy(l.angularVelocity)):d.hasAngularVelocity=!1,this.dispatchEvent(IC)))}return d!==null&&(d.visible=l!==null),p!==null&&(p.visible=f!==null),_!==null&&(_.visible=h!==null),this}_getHandJoint(e,i){if(e.joints[i.jointName]===void 0){const s=new du;s.matrixAutoUpdate=!1,s.visible=!1,e.joints[i.jointName]=s,e.add(s)}return e.joints[i.jointName]}}const BC=`
void main() {

	gl_Position = vec4( position, 1.0 );

}`,FC=`
uniform sampler2DArray depthColor;
uniform float depthWidth;
uniform float depthHeight;

void main() {

	vec2 coord = vec2( gl_FragCoord.x / depthWidth, gl_FragCoord.y / depthHeight );

	if ( coord.x >= 1.0 ) {

		gl_FragDepth = texture( depthColor, vec3( coord.x - 1.0, coord.y, 1 ) ).r;

	} else {

		gl_FragDepth = texture( depthColor, vec3( coord.x, coord.y, 0 ) ).r;

	}

}`;class HC{constructor(){this.texture=null,this.mesh=null,this.depthNear=0,this.depthFar=0}init(e,i,s){if(this.texture===null){const l=new Wn,f=e.properties.get(l);f.__webglTexture=i.texture,(i.depthNear!=s.depthNear||i.depthFar!=s.depthFar)&&(this.depthNear=i.depthNear,this.depthFar=i.depthFar),this.texture=l}}getMesh(e){if(this.texture!==null&&this.mesh===null){const i=e.cameras[0].viewport,s=new dr({vertexShader:BC,fragmentShader:FC,uniforms:{depthColor:{value:this.texture},depthWidth:{value:i.z},depthHeight:{value:i.w}}});this.mesh=new Li(new Du(20,20),s)}return this.mesh}reset(){this.texture=null,this.mesh=null}getDepthTexture(){return this.texture}}class GC extends lo{constructor(e,i){super();const s=this;let l=null,f=1,h=null,d="local-floor",p=1,_=null,v=null,g=null,S=null,M=null,b=null;const C=new HC,y=i.getContextAttributes();let x=null,z=null;const P=[],U=[],nt=new Ue;let G=null;const O=new Si;O.viewport=new Je;const F=new Si;F.viewport=new Je;const D=[O,F],w=new zC;let B=null,ut=null;this.cameraAutoUpdate=!0,this.enabled=!1,this.isPresenting=!1,this.getController=function(A){let H=P[A];return H===void 0&&(H=new qd,P[A]=H),H.getTargetRaySpace()},this.getControllerGrip=function(A){let H=P[A];return H===void 0&&(H=new qd,P[A]=H),H.getGripSpace()},this.getHand=function(A){let H=P[A];return H===void 0&&(H=new qd,P[A]=H),H.getHandSpace()};function ct(A){const H=U.indexOf(A.inputSource);if(H===-1)return;const tt=P[H];tt!==void 0&&(tt.update(A.inputSource,A.frame,_||h),tt.dispatchEvent({type:A.type,data:A.inputSource}))}function gt(){l.removeEventListener("select",ct),l.removeEventListener("selectstart",ct),l.removeEventListener("selectend",ct),l.removeEventListener("squeeze",ct),l.removeEventListener("squeezestart",ct),l.removeEventListener("squeezeend",ct),l.removeEventListener("end",gt),l.removeEventListener("inputsourceschange",st);for(let A=0;A<P.length;A++){const H=U[A];H!==null&&(U[A]=null,P[A].disconnect(H))}B=null,ut=null,C.reset(),e.setRenderTarget(x),M=null,S=null,g=null,l=null,z=null,Dt.stop(),s.isPresenting=!1,e.setPixelRatio(G),e.setSize(nt.width,nt.height,!1),s.dispatchEvent({type:"sessionend"})}this.setFramebufferScaleFactor=function(A){f=A,s.isPresenting===!0&&console.warn("THREE.WebXRManager: Cannot change framebuffer scale while presenting.")},this.setReferenceSpaceType=function(A){d=A,s.isPresenting===!0&&console.warn("THREE.WebXRManager: Cannot change reference space type while presenting.")},this.getReferenceSpace=function(){return _||h},this.setReferenceSpace=function(A){_=A},this.getBaseLayer=function(){return S!==null?S:M},this.getBinding=function(){return g},this.getFrame=function(){return b},this.getSession=function(){return l},this.setSession=async function(A){if(l=A,l!==null){if(x=e.getRenderTarget(),l.addEventListener("select",ct),l.addEventListener("selectstart",ct),l.addEventListener("selectend",ct),l.addEventListener("squeeze",ct),l.addEventListener("squeezestart",ct),l.addEventListener("squeezeend",ct),l.addEventListener("end",gt),l.addEventListener("inputsourceschange",st),y.xrCompatible!==!0&&await i.makeXRCompatible(),G=e.getPixelRatio(),e.getSize(nt),l.renderState.layers===void 0){const H={antialias:y.antialias,alpha:!0,depth:y.depth,stencil:y.stencil,framebufferScaleFactor:f};M=new XRWebGLLayer(l,i,H),l.updateRenderState({baseLayer:M}),e.setPixelRatio(1),e.setSize(M.framebufferWidth,M.framebufferHeight,!1),z=new Kr(M.framebufferWidth,M.framebufferHeight,{format:Ni,type:Ta,colorSpace:e.outputColorSpace,stencilBuffer:y.stencil})}else{let H=null,tt=null,at=null;y.depth&&(at=y.stencil?i.DEPTH24_STENCIL8:i.DEPTH_COMPONENT24,H=y.stencil?ro:$s,tt=y.stencil?ao:Zr);const Mt={colorFormat:i.RGBA8,depthFormat:at,scaleFactor:f};g=new XRWebGLBinding(l,i),S=g.createProjectionLayer(Mt),l.updateRenderState({layers:[S]}),e.setPixelRatio(1),e.setSize(S.textureWidth,S.textureHeight,!1),z=new Kr(S.textureWidth,S.textureHeight,{format:Ni,type:Ta,depthTexture:new rS(S.textureWidth,S.textureHeight,tt,void 0,void 0,void 0,void 0,void 0,void 0,H),stencilBuffer:y.stencil,colorSpace:e.outputColorSpace,samples:y.antialias?4:0,resolveDepthBuffer:S.ignoreDepthValues===!1})}z.isXRRenderTarget=!0,this.setFoveation(p),_=null,h=await l.requestReferenceSpace(d),Dt.setContext(l),Dt.start(),s.isPresenting=!0,s.dispatchEvent({type:"sessionstart"})}},this.getEnvironmentBlendMode=function(){if(l!==null)return l.environmentBlendMode},this.getDepthTexture=function(){return C.getDepthTexture()};function st(A){for(let H=0;H<A.removed.length;H++){const tt=A.removed[H],at=U.indexOf(tt);at>=0&&(U[at]=null,P[at].disconnect(tt))}for(let H=0;H<A.added.length;H++){const tt=A.added[H];let at=U.indexOf(tt);if(at===-1){for(let Ct=0;Ct<P.length;Ct++)if(Ct>=U.length){U.push(tt),at=Ct;break}else if(U[Ct]===null){U[Ct]=tt,at=Ct;break}if(at===-1)break}const Mt=P[at];Mt&&Mt.connect(tt)}}const q=new rt,it=new rt;function j(A,H,tt){q.setFromMatrixPosition(H.matrixWorld),it.setFromMatrixPosition(tt.matrixWorld);const at=q.distanceTo(it),Mt=H.projectionMatrix.elements,Ct=tt.projectionMatrix.elements,Ut=Mt[14]/(Mt[10]-1),Et=Mt[14]/(Mt[10]+1),At=(Mt[9]+1)/Mt[5],pe=(Mt[9]-1)/Mt[5],X=(Mt[8]-1)/Mt[0],$e=(Ct[8]+1)/Ct[0],ae=Ut*X,Jt=Ut*$e,Rt=at/(-X+$e),he=Rt*-X;if(H.matrixWorld.decompose(A.position,A.quaternion,A.scale),A.translateX(he),A.translateZ(Rt),A.matrixWorld.compose(A.position,A.quaternion,A.scale),A.matrixWorldInverse.copy(A.matrixWorld).invert(),Mt[10]===-1)A.projectionMatrix.copy(H.projectionMatrix),A.projectionMatrixInverse.copy(H.projectionMatrixInverse);else{const Vt=Ut+Rt,N=Et+Rt,T=ae-he,J=Jt+(at-he),pt=At*Et/N*Vt,xt=pe*Et/N*Vt;A.projectionMatrix.makePerspective(T,J,pt,xt,Vt,N),A.projectionMatrixInverse.copy(A.projectionMatrix).invert()}}function St(A,H){H===null?A.matrixWorld.copy(A.matrix):A.matrixWorld.multiplyMatrices(H.matrixWorld,A.matrix),A.matrixWorldInverse.copy(A.matrixWorld).invert()}this.updateCamera=function(A){if(l===null)return;let H=A.near,tt=A.far;C.texture!==null&&(C.depthNear>0&&(H=C.depthNear),C.depthFar>0&&(tt=C.depthFar)),w.near=F.near=O.near=H,w.far=F.far=O.far=tt,(B!==w.near||ut!==w.far)&&(l.updateRenderState({depthNear:w.near,depthFar:w.far}),B=w.near,ut=w.far),O.layers.mask=A.layers.mask|2,F.layers.mask=A.layers.mask|4,w.layers.mask=O.layers.mask|F.layers.mask;const at=A.parent,Mt=w.cameras;St(w,at);for(let Ct=0;Ct<Mt.length;Ct++)St(Mt[Ct],at);Mt.length===2?j(w,O,F):w.projectionMatrix.copy(O.projectionMatrix),yt(A,w,at)};function yt(A,H,tt){tt===null?A.matrix.copy(H.matrixWorld):(A.matrix.copy(tt.matrixWorld),A.matrix.invert(),A.matrix.multiply(H.matrixWorld)),A.matrix.decompose(A.position,A.quaternion,A.scale),A.updateMatrixWorld(!0),A.projectionMatrix.copy(H.projectionMatrix),A.projectionMatrixInverse.copy(H.projectionMatrixInverse),A.isPerspectiveCamera&&(A.fov=Op*2*Math.atan(1/A.projectionMatrix.elements[5]),A.zoom=1)}this.getCamera=function(){return w},this.getFoveation=function(){if(!(S===null&&M===null))return p},this.setFoveation=function(A){p=A,S!==null&&(S.fixedFoveation=A),M!==null&&M.fixedFoveation!==void 0&&(M.fixedFoveation=A)},this.hasDepthSensing=function(){return C.texture!==null},this.getDepthSensingMesh=function(){return C.getMesh(w)};let Gt=null;function ne(A,H){if(v=H.getViewerPose(_||h),b=H,v!==null){const tt=v.views;M!==null&&(e.setRenderTargetFramebuffer(z,M.framebuffer),e.setRenderTarget(z));let at=!1;tt.length!==w.cameras.length&&(w.cameras.length=0,at=!0);for(let Ct=0;Ct<tt.length;Ct++){const Ut=tt[Ct];let Et=null;if(M!==null)Et=M.getViewport(Ut);else{const pe=g.getViewSubImage(S,Ut);Et=pe.viewport,Ct===0&&(e.setRenderTargetTextures(z,pe.colorTexture,S.ignoreDepthValues?void 0:pe.depthStencilTexture),e.setRenderTarget(z))}let At=D[Ct];At===void 0&&(At=new Si,At.layers.enable(Ct),At.viewport=new Je,D[Ct]=At),At.matrix.fromArray(Ut.transform.matrix),At.matrix.decompose(At.position,At.quaternion,At.scale),At.projectionMatrix.fromArray(Ut.projectionMatrix),At.projectionMatrixInverse.copy(At.projectionMatrix).invert(),At.viewport.set(Et.x,Et.y,Et.width,Et.height),Ct===0&&(w.matrix.copy(At.matrix),w.matrix.decompose(w.position,w.quaternion,w.scale)),at===!0&&w.cameras.push(At)}const Mt=l.enabledFeatures;if(Mt&&Mt.includes("depth-sensing")){const Ct=g.getDepthInformation(tt[0]);Ct&&Ct.isValid&&Ct.texture&&C.init(e,Ct,l.renderState)}}for(let tt=0;tt<P.length;tt++){const at=U[tt],Mt=P[tt];at!==null&&Mt!==void 0&&Mt.update(at,H,_||h)}Gt&&Gt(A,H),H.detectedPlanes&&s.dispatchEvent({type:"planesdetected",data:H}),b=null}const Dt=new iS;Dt.setAnimationLoop(ne),this.setAnimationLoop=function(A){Gt=A},this.dispose=function(){}}}const kr=new Zi,VC=new We;function kC(o,e){function i(y,x){y.matrixAutoUpdate===!0&&y.updateMatrix(),x.value.copy(y.matrix)}function s(y,x){x.color.getRGB(y.fogColor.value,tS(o)),x.isFog?(y.fogNear.value=x.near,y.fogFar.value=x.far):x.isFogExp2&&(y.fogDensity.value=x.density)}function l(y,x,z,P,U){x.isMeshBasicMaterial||x.isMeshLambertMaterial?f(y,x):x.isMeshToonMaterial?(f(y,x),g(y,x)):x.isMeshPhongMaterial?(f(y,x),v(y,x)):x.isMeshStandardMaterial?(f(y,x),S(y,x),x.isMeshPhysicalMaterial&&M(y,x,U)):x.isMeshMatcapMaterial?(f(y,x),b(y,x)):x.isMeshDepthMaterial?f(y,x):x.isMeshDistanceMaterial?(f(y,x),C(y,x)):x.isMeshNormalMaterial?f(y,x):x.isLineBasicMaterial?(h(y,x),x.isLineDashedMaterial&&d(y,x)):x.isPointsMaterial?p(y,x,z,P):x.isSpriteMaterial?_(y,x):x.isShadowMaterial?(y.color.value.copy(x.color),y.opacity.value=x.opacity):x.isShaderMaterial&&(x.uniformsNeedUpdate=!1)}function f(y,x){y.opacity.value=x.opacity,x.color&&y.diffuse.value.copy(x.color),x.emissive&&y.emissive.value.copy(x.emissive).multiplyScalar(x.emissiveIntensity),x.map&&(y.map.value=x.map,i(x.map,y.mapTransform)),x.alphaMap&&(y.alphaMap.value=x.alphaMap,i(x.alphaMap,y.alphaMapTransform)),x.bumpMap&&(y.bumpMap.value=x.bumpMap,i(x.bumpMap,y.bumpMapTransform),y.bumpScale.value=x.bumpScale,x.side===Yn&&(y.bumpScale.value*=-1)),x.normalMap&&(y.normalMap.value=x.normalMap,i(x.normalMap,y.normalMapTransform),y.normalScale.value.copy(x.normalScale),x.side===Yn&&y.normalScale.value.negate()),x.displacementMap&&(y.displacementMap.value=x.displacementMap,i(x.displacementMap,y.displacementMapTransform),y.displacementScale.value=x.displacementScale,y.displacementBias.value=x.displacementBias),x.emissiveMap&&(y.emissiveMap.value=x.emissiveMap,i(x.emissiveMap,y.emissiveMapTransform)),x.specularMap&&(y.specularMap.value=x.specularMap,i(x.specularMap,y.specularMapTransform)),x.alphaTest>0&&(y.alphaTest.value=x.alphaTest);const z=e.get(x),P=z.envMap,U=z.envMapRotation;P&&(y.envMap.value=P,kr.copy(U),kr.x*=-1,kr.y*=-1,kr.z*=-1,P.isCubeTexture&&P.isRenderTargetTexture===!1&&(kr.y*=-1,kr.z*=-1),y.envMapRotation.value.setFromMatrix4(VC.makeRotationFromEuler(kr)),y.flipEnvMap.value=P.isCubeTexture&&P.isRenderTargetTexture===!1?-1:1,y.reflectivity.value=x.reflectivity,y.ior.value=x.ior,y.refractionRatio.value=x.refractionRatio),x.lightMap&&(y.lightMap.value=x.lightMap,y.lightMapIntensity.value=x.lightMapIntensity,i(x.lightMap,y.lightMapTransform)),x.aoMap&&(y.aoMap.value=x.aoMap,y.aoMapIntensity.value=x.aoMapIntensity,i(x.aoMap,y.aoMapTransform))}function h(y,x){y.diffuse.value.copy(x.color),y.opacity.value=x.opacity,x.map&&(y.map.value=x.map,i(x.map,y.mapTransform))}function d(y,x){y.dashSize.value=x.dashSize,y.totalSize.value=x.dashSize+x.gapSize,y.scale.value=x.scale}function p(y,x,z,P){y.diffuse.value.copy(x.color),y.opacity.value=x.opacity,y.size.value=x.size*z,y.scale.value=P*.5,x.map&&(y.map.value=x.map,i(x.map,y.uvTransform)),x.alphaMap&&(y.alphaMap.value=x.alphaMap,i(x.alphaMap,y.alphaMapTransform)),x.alphaTest>0&&(y.alphaTest.value=x.alphaTest)}function _(y,x){y.diffuse.value.copy(x.color),y.opacity.value=x.opacity,y.rotation.value=x.rotation,x.map&&(y.map.value=x.map,i(x.map,y.mapTransform)),x.alphaMap&&(y.alphaMap.value=x.alphaMap,i(x.alphaMap,y.alphaMapTransform)),x.alphaTest>0&&(y.alphaTest.value=x.alphaTest)}function v(y,x){y.specular.value.copy(x.specular),y.shininess.value=Math.max(x.shininess,1e-4)}function g(y,x){x.gradientMap&&(y.gradientMap.value=x.gradientMap)}function S(y,x){y.metalness.value=x.metalness,x.metalnessMap&&(y.metalnessMap.value=x.metalnessMap,i(x.metalnessMap,y.metalnessMapTransform)),y.roughness.value=x.roughness,x.roughnessMap&&(y.roughnessMap.value=x.roughnessMap,i(x.roughnessMap,y.roughnessMapTransform)),x.envMap&&(y.envMapIntensity.value=x.envMapIntensity)}function M(y,x,z){y.ior.value=x.ior,x.sheen>0&&(y.sheenColor.value.copy(x.sheenColor).multiplyScalar(x.sheen),y.sheenRoughness.value=x.sheenRoughness,x.sheenColorMap&&(y.sheenColorMap.value=x.sheenColorMap,i(x.sheenColorMap,y.sheenColorMapTransform)),x.sheenRoughnessMap&&(y.sheenRoughnessMap.value=x.sheenRoughnessMap,i(x.sheenRoughnessMap,y.sheenRoughnessMapTransform))),x.clearcoat>0&&(y.clearcoat.value=x.clearcoat,y.clearcoatRoughness.value=x.clearcoatRoughness,x.clearcoatMap&&(y.clearcoatMap.value=x.clearcoatMap,i(x.clearcoatMap,y.clearcoatMapTransform)),x.clearcoatRoughnessMap&&(y.clearcoatRoughnessMap.value=x.clearcoatRoughnessMap,i(x.clearcoatRoughnessMap,y.clearcoatRoughnessMapTransform)),x.clearcoatNormalMap&&(y.clearcoatNormalMap.value=x.clearcoatNormalMap,i(x.clearcoatNormalMap,y.clearcoatNormalMapTransform),y.clearcoatNormalScale.value.copy(x.clearcoatNormalScale),x.side===Yn&&y.clearcoatNormalScale.value.negate())),x.dispersion>0&&(y.dispersion.value=x.dispersion),x.iridescence>0&&(y.iridescence.value=x.iridescence,y.iridescenceIOR.value=x.iridescenceIOR,y.iridescenceThicknessMinimum.value=x.iridescenceThicknessRange[0],y.iridescenceThicknessMaximum.value=x.iridescenceThicknessRange[1],x.iridescenceMap&&(y.iridescenceMap.value=x.iridescenceMap,i(x.iridescenceMap,y.iridescenceMapTransform)),x.iridescenceThicknessMap&&(y.iridescenceThicknessMap.value=x.iridescenceThicknessMap,i(x.iridescenceThicknessMap,y.iridescenceThicknessMapTransform))),x.transmission>0&&(y.transmission.value=x.transmission,y.transmissionSamplerMap.value=z.texture,y.transmissionSamplerSize.value.set(z.width,z.height),x.transmissionMap&&(y.transmissionMap.value=x.transmissionMap,i(x.transmissionMap,y.transmissionMapTransform)),y.thickness.value=x.thickness,x.thicknessMap&&(y.thicknessMap.value=x.thicknessMap,i(x.thicknessMap,y.thicknessMapTransform)),y.attenuationDistance.value=x.attenuationDistance,y.attenuationColor.value.copy(x.attenuationColor)),x.anisotropy>0&&(y.anisotropyVector.value.set(x.anisotropy*Math.cos(x.anisotropyRotation),x.anisotropy*Math.sin(x.anisotropyRotation)),x.anisotropyMap&&(y.anisotropyMap.value=x.anisotropyMap,i(x.anisotropyMap,y.anisotropyMapTransform))),y.specularIntensity.value=x.specularIntensity,y.specularColor.value.copy(x.specularColor),x.specularColorMap&&(y.specularColorMap.value=x.specularColorMap,i(x.specularColorMap,y.specularColorMapTransform)),x.specularIntensityMap&&(y.specularIntensityMap.value=x.specularIntensityMap,i(x.specularIntensityMap,y.specularIntensityMapTransform))}function b(y,x){x.matcap&&(y.matcap.value=x.matcap)}function C(y,x){const z=e.get(x).light;y.referencePosition.value.setFromMatrixPosition(z.matrixWorld),y.nearDistance.value=z.shadow.camera.near,y.farDistance.value=z.shadow.camera.far}return{refreshFogUniforms:s,refreshMaterialUniforms:l}}function XC(o,e,i,s){let l={},f={},h=[];const d=o.getParameter(o.MAX_UNIFORM_BUFFER_BINDINGS);function p(z,P){const U=P.program;s.uniformBlockBinding(z,U)}function _(z,P){let U=l[z.id];U===void 0&&(b(z),U=v(z),l[z.id]=U,z.addEventListener("dispose",y));const nt=P.program;s.updateUBOMapping(z,nt);const G=e.render.frame;f[z.id]!==G&&(S(z),f[z.id]=G)}function v(z){const P=g();z.__bindingPointIndex=P;const U=o.createBuffer(),nt=z.__size,G=z.usage;return o.bindBuffer(o.UNIFORM_BUFFER,U),o.bufferData(o.UNIFORM_BUFFER,nt,G),o.bindBuffer(o.UNIFORM_BUFFER,null),o.bindBufferBase(o.UNIFORM_BUFFER,P,U),U}function g(){for(let z=0;z<d;z++)if(h.indexOf(z)===-1)return h.push(z),z;return console.error("THREE.WebGLRenderer: Maximum number of simultaneously usable uniforms groups reached."),0}function S(z){const P=l[z.id],U=z.uniforms,nt=z.__cache;o.bindBuffer(o.UNIFORM_BUFFER,P);for(let G=0,O=U.length;G<O;G++){const F=Array.isArray(U[G])?U[G]:[U[G]];for(let D=0,w=F.length;D<w;D++){const B=F[D];if(M(B,G,D,nt)===!0){const ut=B.__offset,ct=Array.isArray(B.value)?B.value:[B.value];let gt=0;for(let st=0;st<ct.length;st++){const q=ct[st],it=C(q);typeof q=="number"||typeof q=="boolean"?(B.__data[0]=q,o.bufferSubData(o.UNIFORM_BUFFER,ut+gt,B.__data)):q.isMatrix3?(B.__data[0]=q.elements[0],B.__data[1]=q.elements[1],B.__data[2]=q.elements[2],B.__data[3]=0,B.__data[4]=q.elements[3],B.__data[5]=q.elements[4],B.__data[6]=q.elements[5],B.__data[7]=0,B.__data[8]=q.elements[6],B.__data[9]=q.elements[7],B.__data[10]=q.elements[8],B.__data[11]=0):(q.toArray(B.__data,gt),gt+=it.storage/Float32Array.BYTES_PER_ELEMENT)}o.bufferSubData(o.UNIFORM_BUFFER,ut,B.__data)}}}o.bindBuffer(o.UNIFORM_BUFFER,null)}function M(z,P,U,nt){const G=z.value,O=P+"_"+U;if(nt[O]===void 0)return typeof G=="number"||typeof G=="boolean"?nt[O]=G:nt[O]=G.clone(),!0;{const F=nt[O];if(typeof G=="number"||typeof G=="boolean"){if(F!==G)return nt[O]=G,!0}else if(F.equals(G)===!1)return F.copy(G),!0}return!1}function b(z){const P=z.uniforms;let U=0;const nt=16;for(let O=0,F=P.length;O<F;O++){const D=Array.isArray(P[O])?P[O]:[P[O]];for(let w=0,B=D.length;w<B;w++){const ut=D[w],ct=Array.isArray(ut.value)?ut.value:[ut.value];for(let gt=0,st=ct.length;gt<st;gt++){const q=ct[gt],it=C(q),j=U%nt,St=j%it.boundary,yt=j+St;U+=St,yt!==0&&nt-yt<it.storage&&(U+=nt-yt),ut.__data=new Float32Array(it.storage/Float32Array.BYTES_PER_ELEMENT),ut.__offset=U,U+=it.storage}}}const G=U%nt;return G>0&&(U+=nt-G),z.__size=U,z.__cache={},this}function C(z){const P={boundary:0,storage:0};return typeof z=="number"||typeof z=="boolean"?(P.boundary=4,P.storage=4):z.isVector2?(P.boundary=8,P.storage=8):z.isVector3||z.isColor?(P.boundary=16,P.storage=12):z.isVector4?(P.boundary=16,P.storage=16):z.isMatrix3?(P.boundary=48,P.storage=48):z.isMatrix4?(P.boundary=64,P.storage=64):z.isTexture?console.warn("THREE.WebGLRenderer: Texture samplers can not be part of an uniforms group."):console.warn("THREE.WebGLRenderer: Unsupported uniform value type.",z),P}function y(z){const P=z.target;P.removeEventListener("dispose",y);const U=h.indexOf(P.__bindingPointIndex);h.splice(U,1),o.deleteBuffer(l[P.id]),delete l[P.id],delete f[P.id]}function x(){for(const z in l)o.deleteBuffer(l[z]);h=[],l={},f={}}return{bind:p,update:_,dispose:x}}class qC{constructor(e={}){const{canvas:i=LT(),context:s=null,depth:l=!0,stencil:f=!1,alpha:h=!1,antialias:d=!1,premultipliedAlpha:p=!0,preserveDrawingBuffer:_=!1,powerPreference:v="default",failIfMajorPerformanceCaveat:g=!1,reverseDepthBuffer:S=!1}=e;this.isWebGLRenderer=!0;let M;if(s!==null){if(typeof WebGLRenderingContext<"u"&&s instanceof WebGLRenderingContext)throw new Error("THREE.WebGLRenderer: WebGL 1 is not supported since r163.");M=s.getContextAttributes().alpha}else M=h;const b=new Uint32Array(4),C=new Int32Array(4);let y=null,x=null;const z=[],P=[];this.domElement=i,this.debug={checkShaderErrors:!0,onShaderError:null},this.autoClear=!0,this.autoClearColor=!0,this.autoClearDepth=!0,this.autoClearStencil=!0,this.sortObjects=!0,this.clippingPlanes=[],this.localClippingEnabled=!1,this._outputColorSpace=xi,this.toneMapping=fr,this.toneMappingExposure=1;const U=this;let nt=!1,G=0,O=0,F=null,D=-1,w=null;const B=new Je,ut=new Je;let ct=null;const gt=new Ee(0);let st=0,q=i.width,it=i.height,j=1,St=null,yt=null;const Gt=new Je(0,0,q,it),ne=new Je(0,0,q,it);let Dt=!1;const A=new jp;let H=!1,tt=!1;const at=new We,Mt=new We,Ct=new rt,Ut=new Je,Et={background:null,fog:null,environment:null,overrideMaterial:null,isScene:!0};let At=!1;function pe(){return F===null?j:1}let X=s;function $e(R,Z){return i.getContext(R,Z)}try{const R={alpha:!0,depth:l,stencil:f,antialias:d,premultipliedAlpha:p,preserveDrawingBuffer:_,powerPreference:v,failIfMajorPerformanceCaveat:g};if("setAttribute"in i&&i.setAttribute("data-engine",`three.js r${Bp}`),i.addEventListener("webglcontextlost",vt,!1),i.addEventListener("webglcontextrestored",Pt,!1),i.addEventListener("webglcontextcreationerror",Ft,!1),X===null){const Z="webgl2";if(X=$e(Z,R),X===null)throw $e(Z)?new Error("Error creating WebGL context with your selected attributes."):new Error("Error creating WebGL context.")}}catch(R){throw console.error("THREE.WebGLRenderer: "+R.message),R}let ae,Jt,Rt,he,Vt,N,T,J,pt,xt,mt,Zt,Lt,It,ve,Tt,Xt,te,ie,kt,_e,le,Ie,V;function Ot(){ae=new KA(X),ae.init(),le=new PC(X,ae),Jt=new XA(X,ae,e,le),Rt=new NC(X,ae),Jt.reverseDepthBuffer&&S&&Rt.buffers.depth.setReversed(!0),he=new $A(X),Vt=new _C,N=new OC(X,ae,Rt,Vt,Jt,le,he),T=new YA(U),J=new ZA(U),pt=new sb(X),Ie=new VA(X,pt),xt=new QA(X,pt,he,Ie),mt=new eR(X,xt,pt,he),ie=new tR(X,Jt,N),Tt=new qA(Vt),Zt=new gC(U,T,J,ae,Jt,Ie,Tt),Lt=new kC(U,Vt),It=new xC,ve=new bC(ae),te=new GA(U,T,J,Rt,mt,M,p),Xt=new DC(U,mt,Jt),V=new XC(X,he,Jt,Rt),kt=new kA(X,ae,he),_e=new JA(X,ae,he),he.programs=Zt.programs,U.capabilities=Jt,U.extensions=ae,U.properties=Vt,U.renderLists=It,U.shadowMap=Xt,U.state=Rt,U.info=he}Ot();const ft=new GC(U,X);this.xr=ft,this.getContext=function(){return X},this.getContextAttributes=function(){return X.getContextAttributes()},this.forceContextLoss=function(){const R=ae.get("WEBGL_lose_context");R&&R.loseContext()},this.forceContextRestore=function(){const R=ae.get("WEBGL_lose_context");R&&R.restoreContext()},this.getPixelRatio=function(){return j},this.setPixelRatio=function(R){R!==void 0&&(j=R,this.setSize(q,it,!1))},this.getSize=function(R){return R.set(q,it)},this.setSize=function(R,Z,ot=!0){if(ft.isPresenting){console.warn("THREE.WebGLRenderer: Can't change size while VR device is presenting.");return}q=R,it=Z,i.width=Math.floor(R*j),i.height=Math.floor(Z*j),ot===!0&&(i.style.width=R+"px",i.style.height=Z+"px"),this.setViewport(0,0,R,Z)},this.getDrawingBufferSize=function(R){return R.set(q*j,it*j).floor()},this.setDrawingBufferSize=function(R,Z,ot){q=R,it=Z,j=ot,i.width=Math.floor(R*ot),i.height=Math.floor(Z*ot),this.setViewport(0,0,R,Z)},this.getCurrentViewport=function(R){return R.copy(B)},this.getViewport=function(R){return R.copy(Gt)},this.setViewport=function(R,Z,ot,lt){R.isVector4?Gt.set(R.x,R.y,R.z,R.w):Gt.set(R,Z,ot,lt),Rt.viewport(B.copy(Gt).multiplyScalar(j).round())},this.getScissor=function(R){return R.copy(ne)},this.setScissor=function(R,Z,ot,lt){R.isVector4?ne.set(R.x,R.y,R.z,R.w):ne.set(R,Z,ot,lt),Rt.scissor(ut.copy(ne).multiplyScalar(j).round())},this.getScissorTest=function(){return Dt},this.setScissorTest=function(R){Rt.setScissorTest(Dt=R)},this.setOpaqueSort=function(R){St=R},this.setTransparentSort=function(R){yt=R},this.getClearColor=function(R){return R.copy(te.getClearColor())},this.setClearColor=function(){te.setClearColor.apply(te,arguments)},this.getClearAlpha=function(){return te.getClearAlpha()},this.setClearAlpha=function(){te.setClearAlpha.apply(te,arguments)},this.clear=function(R=!0,Z=!0,ot=!0){let lt=0;if(R){let K=!1;if(F!==null){const bt=F.texture.format;K=bt===Xp||bt===kp||bt===Vp}if(K){const bt=F.texture.type,zt=bt===Ta||bt===Zr||bt===pl||bt===ao||bt===Hp||bt===Gp,Wt=te.getClearColor(),jt=te.getClearAlpha(),$t=Wt.r,Kt=Wt.g,Bt=Wt.b;zt?(b[0]=$t,b[1]=Kt,b[2]=Bt,b[3]=jt,X.clearBufferuiv(X.COLOR,0,b)):(C[0]=$t,C[1]=Kt,C[2]=Bt,C[3]=jt,X.clearBufferiv(X.COLOR,0,C))}else lt|=X.COLOR_BUFFER_BIT}Z&&(lt|=X.DEPTH_BUFFER_BIT),ot&&(lt|=X.STENCIL_BUFFER_BIT,this.state.buffers.stencil.setMask(4294967295)),X.clear(lt)},this.clearColor=function(){this.clear(!0,!1,!1)},this.clearDepth=function(){this.clear(!1,!0,!1)},this.clearStencil=function(){this.clear(!1,!1,!0)},this.dispose=function(){i.removeEventListener("webglcontextlost",vt,!1),i.removeEventListener("webglcontextrestored",Pt,!1),i.removeEventListener("webglcontextcreationerror",Ft,!1),It.dispose(),ve.dispose(),Vt.dispose(),T.dispose(),J.dispose(),mt.dispose(),Ie.dispose(),V.dispose(),Zt.dispose(),ft.dispose(),ft.removeEventListener("sessionstart",bn),ft.removeEventListener("sessionend",Sl),Ki.stop()};function vt(R){R.preventDefault(),console.log("THREE.WebGLRenderer: Context Lost."),nt=!0}function Pt(){console.log("THREE.WebGLRenderer: Context Restored."),nt=!1;const R=he.autoReset,Z=Xt.enabled,ot=Xt.autoUpdate,lt=Xt.needsUpdate,K=Xt.type;Ot(),he.autoReset=R,Xt.enabled=Z,Xt.autoUpdate=ot,Xt.needsUpdate=lt,Xt.type=K}function Ft(R){console.error("THREE.WebGLRenderer: A WebGL context could not be created. Reason: ",R.statusMessage)}function se(R){const Z=R.target;Z.removeEventListener("dispose",se),qe(Z)}function qe(R){hn(R),Vt.remove(R)}function hn(R){const Z=Vt.get(R).programs;Z!==void 0&&(Z.forEach(function(ot){Zt.releaseProgram(ot)}),R.isShaderMaterial&&Zt.releaseShaderCache(R))}this.renderBufferDirect=function(R,Z,ot,lt,K,bt){Z===null&&(Z=Et);const zt=K.isMesh&&K.matrixWorld.determinant()<0,Wt=Lu(R,Z,ot,lt,K);Rt.setMaterial(lt,zt);let jt=ot.index,$t=1;if(lt.wireframe===!0){if(jt=xt.getWireframeAttribute(ot),jt===void 0)return;$t=2}const Kt=ot.drawRange,Bt=ot.attributes.position;let me=Kt.start*$t,Le=(Kt.start+Kt.count)*$t;bt!==null&&(me=Math.max(me,bt.start*$t),Le=Math.min(Le,(bt.start+bt.count)*$t)),jt!==null?(me=Math.max(me,0),Le=Math.min(Le,jt.count)):Bt!=null&&(me=Math.max(me,0),Le=Math.min(Le,Bt.count));const He=Le-me;if(He<0||He===1/0)return;Ie.setup(K,lt,Wt,ot,jt);let An,Re=kt;if(jt!==null&&(An=pt.get(jt),Re=_e,Re.setIndex(An)),K.isMesh)lt.wireframe===!0?(Rt.setLineWidth(lt.wireframeLinewidth*pe()),Re.setMode(X.LINES)):Re.setMode(X.TRIANGLES);else if(K.isLine){let Yt=lt.linewidth;Yt===void 0&&(Yt=1),Rt.setLineWidth(Yt*pe()),K.isLineSegments?Re.setMode(X.LINES):K.isLineLoop?Re.setMode(X.LINE_LOOP):Re.setMode(X.LINE_STRIP)}else K.isPoints?Re.setMode(X.POINTS):K.isSprite&&Re.setMode(X.TRIANGLES);if(K.isBatchedMesh)if(K._multiDrawInstances!==null)Re.renderMultiDrawInstances(K._multiDrawStarts,K._multiDrawCounts,K._multiDrawCount,K._multiDrawInstances);else if(ae.get("WEBGL_multi_draw"))Re.renderMultiDraw(K._multiDrawStarts,K._multiDrawCounts,K._multiDrawCount);else{const Yt=K._multiDrawStarts,Bn=K._multiDrawCounts,be=K._multiDrawCount,on=jt?pt.get(jt).bytesPerElement:1,Zn=Vt.get(lt).currentProgram.getUniforms();for(let ln=0;ln<be;ln++)Zn.setValue(X,"_gl_DrawID",ln),Re.render(Yt[ln]/on,Bn[ln])}else if(K.isInstancedMesh)Re.renderInstances(me,He,K.count);else if(ot.isInstancedBufferGeometry){const Yt=ot._maxInstanceCount!==void 0?ot._maxInstanceCount:1/0,Bn=Math.min(ot.instanceCount,Yt);Re.renderInstances(me,He,Bn)}else Re.render(me,He)};function Te(R,Z,ot){R.transparent===!0&&R.side===xa&&R.forceSinglePass===!1?(R.side=Yn,R.needsUpdate=!0,Ji(R,Z,ot),R.side=hr,R.needsUpdate=!0,Ji(R,Z,ot),R.side=xa):Ji(R,Z,ot)}this.compile=function(R,Z,ot=null){ot===null&&(ot=R),x=ve.get(ot),x.init(Z),P.push(x),ot.traverseVisible(function(K){K.isLight&&K.layers.test(Z.layers)&&(x.pushLight(K),K.castShadow&&x.pushShadow(K))}),R!==ot&&R.traverseVisible(function(K){K.isLight&&K.layers.test(Z.layers)&&(x.pushLight(K),K.castShadow&&x.pushShadow(K))}),x.setupLights();const lt=new Set;return R.traverse(function(K){if(!(K.isMesh||K.isPoints||K.isLine||K.isSprite))return;const bt=K.material;if(bt)if(Array.isArray(bt))for(let zt=0;zt<bt.length;zt++){const Wt=bt[zt];Te(Wt,ot,K),lt.add(Wt)}else Te(bt,ot,K),lt.add(bt)}),P.pop(),x=null,lt},this.compileAsync=function(R,Z,ot=null){const lt=this.compile(R,Z,ot);return new Promise(K=>{function bt(){if(lt.forEach(function(zt){Vt.get(zt).currentProgram.isReady()&&lt.delete(zt)}),lt.size===0){K(R);return}setTimeout(bt,10)}ae.get("KHR_parallel_shader_compile")!==null?bt():setTimeout(bt,10)})};let Xe=null;function dn(R){Xe&&Xe(R)}function bn(){Ki.stop()}function Sl(){Ki.start()}const Ki=new iS;Ki.setAnimationLoop(dn),typeof self<"u"&&Ki.setContext(self),this.setAnimationLoop=function(R){Xe=R,ft.setAnimationLoop(R),R===null?Ki.stop():Ki.start()},ft.addEventListener("sessionstart",bn),ft.addEventListener("sessionend",Sl),this.render=function(R,Z){if(Z!==void 0&&Z.isCamera!==!0){console.error("THREE.WebGLRenderer.render: camera is not an instance of THREE.Camera.");return}if(nt===!0)return;if(R.matrixWorldAutoUpdate===!0&&R.updateMatrixWorld(),Z.parent===null&&Z.matrixWorldAutoUpdate===!0&&Z.updateMatrixWorld(),ft.enabled===!0&&ft.isPresenting===!0&&(ft.cameraAutoUpdate===!0&&ft.updateCamera(Z),Z=ft.getCamera()),R.isScene===!0&&R.onBeforeRender(U,R,Z,F),x=ve.get(R,P.length),x.init(Z),P.push(x),Mt.multiplyMatrices(Z.projectionMatrix,Z.matrixWorldInverse),A.setFromProjectionMatrix(Mt),tt=this.localClippingEnabled,H=Tt.init(this.clippingPlanes,tt),y=It.get(R,z.length),y.init(),z.push(y),ft.enabled===!0&&ft.isPresenting===!0){const bt=U.xr.getDepthSensingMesh();bt!==null&&fo(bt,Z,-1/0,U.sortObjects)}fo(R,Z,0,U.sortObjects),y.finish(),U.sortObjects===!0&&y.sort(St,yt),At=ft.enabled===!1||ft.isPresenting===!1||ft.hasDepthSensing()===!1,At&&te.addToRenderList(y,R),this.info.render.frame++,H===!0&&Tt.beginShadows();const ot=x.state.shadowsArray;Xt.render(ot,R,Z),H===!0&&Tt.endShadows(),this.info.autoReset===!0&&this.info.reset();const lt=y.opaque,K=y.transmissive;if(x.setupLights(),Z.isArrayCamera){const bt=Z.cameras;if(K.length>0)for(let zt=0,Wt=bt.length;zt<Wt;zt++){const jt=bt[zt];mr(lt,K,R,jt)}At&&te.render(R);for(let zt=0,Wt=bt.length;zt<Wt;zt++){const jt=bt[zt];pr(y,R,jt,jt.viewport)}}else K.length>0&&mr(lt,K,R,Z),At&&te.render(R),pr(y,R,Z);F!==null&&(N.updateMultisampleRenderTarget(F),N.updateRenderTargetMipmap(F)),R.isScene===!0&&R.onAfterRender(U,R,Z),Ie.resetDefaultState(),D=-1,w=null,P.pop(),P.length>0?(x=P[P.length-1],H===!0&&Tt.setGlobalState(U.clippingPlanes,x.state.camera)):x=null,z.pop(),z.length>0?y=z[z.length-1]:y=null};function fo(R,Z,ot,lt){if(R.visible===!1)return;if(R.layers.test(Z.layers)){if(R.isGroup)ot=R.renderOrder;else if(R.isLOD)R.autoUpdate===!0&&R.update(Z);else if(R.isLight)x.pushLight(R),R.castShadow&&x.pushShadow(R);else if(R.isSprite){if(!R.frustumCulled||A.intersectsSprite(R)){lt&&Ut.setFromMatrixPosition(R.matrixWorld).applyMatrix4(Mt);const zt=mt.update(R),Wt=R.material;Wt.visible&&y.push(R,zt,Wt,ot,Ut.z,null)}}else if((R.isMesh||R.isLine||R.isPoints)&&(!R.frustumCulled||A.intersectsObject(R))){const zt=mt.update(R),Wt=R.material;if(lt&&(R.boundingSphere!==void 0?(R.boundingSphere===null&&R.computeBoundingSphere(),Ut.copy(R.boundingSphere.center)):(zt.boundingSphere===null&&zt.computeBoundingSphere(),Ut.copy(zt.boundingSphere.center)),Ut.applyMatrix4(R.matrixWorld).applyMatrix4(Mt)),Array.isArray(Wt)){const jt=zt.groups;for(let $t=0,Kt=jt.length;$t<Kt;$t++){const Bt=jt[$t],me=Wt[Bt.materialIndex];me&&me.visible&&y.push(R,zt,me,ot,Ut.z,Bt)}}else Wt.visible&&y.push(R,zt,Wt,ot,Ut.z,null)}}const bt=R.children;for(let zt=0,Wt=bt.length;zt<Wt;zt++)fo(bt[zt],Z,ot,lt)}function pr(R,Z,ot,lt){const K=R.opaque,bt=R.transmissive,zt=R.transparent;x.setupLightsView(ot),H===!0&&Tt.setGlobalState(U.clippingPlanes,ot),lt&&Rt.viewport(B.copy(lt)),K.length>0&&Qi(K,Z,ot),bt.length>0&&Qi(bt,Z,ot),zt.length>0&&Qi(zt,Z,ot),Rt.buffers.depth.setTest(!0),Rt.buffers.depth.setMask(!0),Rt.buffers.color.setMask(!0),Rt.setPolygonOffset(!1)}function mr(R,Z,ot,lt){if((ot.isScene===!0?ot.overrideMaterial:null)!==null)return;x.state.transmissionRenderTarget[lt.id]===void 0&&(x.state.transmissionRenderTarget[lt.id]=new Kr(1,1,{generateMipmaps:!0,type:ae.has("EXT_color_buffer_half_float")||ae.has("EXT_color_buffer_float")?ml:Ta,minFilter:jr,samples:4,stencilBuffer:f,resolveDepthBuffer:!1,resolveStencilBuffer:!1,colorSpace:Ce.workingColorSpace}));const bt=x.state.transmissionRenderTarget[lt.id],zt=lt.viewport||B;bt.setSize(zt.z,zt.w);const Wt=U.getRenderTarget();U.setRenderTarget(bt),U.getClearColor(gt),st=U.getClearAlpha(),st<1&&U.setClearColor(16777215,.5),U.clear(),At&&te.render(ot);const jt=U.toneMapping;U.toneMapping=fr;const $t=lt.viewport;if(lt.viewport!==void 0&&(lt.viewport=void 0),x.setupLightsView(lt),H===!0&&Tt.setGlobalState(U.clippingPlanes,lt),Qi(R,ot,lt),N.updateMultisampleRenderTarget(bt),N.updateRenderTargetMipmap(bt),ae.has("WEBGL_multisampled_render_to_texture")===!1){let Kt=!1;for(let Bt=0,me=Z.length;Bt<me;Bt++){const Le=Z[Bt],He=Le.object,An=Le.geometry,Re=Le.material,Yt=Le.group;if(Re.side===xa&&He.layers.test(lt.layers)){const Bn=Re.side;Re.side=Yn,Re.needsUpdate=!0,Pi(He,ot,lt,An,Re,Yt),Re.side=Bn,Re.needsUpdate=!0,Kt=!0}}Kt===!0&&(N.updateMultisampleRenderTarget(bt),N.updateRenderTargetMipmap(bt))}U.setRenderTarget(Wt),U.setClearColor(gt,st),$t!==void 0&&(lt.viewport=$t),U.toneMapping=jt}function Qi(R,Z,ot){const lt=Z.isScene===!0?Z.overrideMaterial:null;for(let K=0,bt=R.length;K<bt;K++){const zt=R[K],Wt=zt.object,jt=zt.geometry,$t=lt===null?zt.material:lt,Kt=zt.group;Wt.layers.test(ot.layers)&&Pi(Wt,Z,ot,jt,$t,Kt)}}function Pi(R,Z,ot,lt,K,bt){R.onBeforeRender(U,Z,ot,lt,K,bt),R.modelViewMatrix.multiplyMatrices(ot.matrixWorldInverse,R.matrixWorld),R.normalMatrix.getNormalMatrix(R.modelViewMatrix),K.onBeforeRender(U,Z,ot,lt,R,bt),K.transparent===!0&&K.side===xa&&K.forceSinglePass===!1?(K.side=Yn,K.needsUpdate=!0,U.renderBufferDirect(ot,Z,lt,K,R,bt),K.side=hr,K.needsUpdate=!0,U.renderBufferDirect(ot,Z,lt,K,R,bt),K.side=xa):U.renderBufferDirect(ot,Z,lt,K,R,bt),R.onAfterRender(U,Z,ot,lt,K,bt)}function Ji(R,Z,ot){Z.isScene!==!0&&(Z=Et);const lt=Vt.get(R),K=x.state.lights,bt=x.state.shadowsArray,zt=K.state.version,Wt=Zt.getParameters(R,K.state,bt,Z,ot),jt=Zt.getProgramCacheKey(Wt);let $t=lt.programs;lt.environment=R.isMeshStandardMaterial?Z.environment:null,lt.fog=Z.fog,lt.envMap=(R.isMeshStandardMaterial?J:T).get(R.envMap||lt.environment),lt.envMapRotation=lt.environment!==null&&R.envMap===null?Z.environmentRotation:R.envMapRotation,$t===void 0&&(R.addEventListener("dispose",se),$t=new Map,lt.programs=$t);let Kt=$t.get(jt);if(Kt!==void 0){if(lt.currentProgram===Kt&&lt.lightsStateVersion===zt)return ho(R,Wt),Kt}else Wt.uniforms=Zt.getUniforms(R),R.onBeforeCompile(Wt,U),Kt=Zt.acquireProgram(Wt,jt),$t.set(jt,Kt),lt.uniforms=Wt.uniforms;const Bt=lt.uniforms;return(!R.isShaderMaterial&&!R.isRawShaderMaterial||R.clipping===!0)&&(Bt.clippingPlanes=Tt.uniform),ho(R,Wt),lt.needsLights=po(R),lt.lightsStateVersion=zt,lt.needsLights&&(Bt.ambientLightColor.value=K.state.ambient,Bt.lightProbe.value=K.state.probe,Bt.directionalLights.value=K.state.directional,Bt.directionalLightShadows.value=K.state.directionalShadow,Bt.spotLights.value=K.state.spot,Bt.spotLightShadows.value=K.state.spotShadow,Bt.rectAreaLights.value=K.state.rectArea,Bt.ltc_1.value=K.state.rectAreaLTC1,Bt.ltc_2.value=K.state.rectAreaLTC2,Bt.pointLights.value=K.state.point,Bt.pointLightShadows.value=K.state.pointShadow,Bt.hemisphereLights.value=K.state.hemi,Bt.directionalShadowMap.value=K.state.directionalShadowMap,Bt.directionalShadowMatrix.value=K.state.directionalShadowMatrix,Bt.spotShadowMap.value=K.state.spotShadowMap,Bt.spotLightMatrix.value=K.state.spotLightMatrix,Bt.spotLightMap.value=K.state.spotLightMap,Bt.pointShadowMap.value=K.state.pointShadowMap,Bt.pointShadowMatrix.value=K.state.pointShadowMatrix),lt.currentProgram=Kt,lt.uniformsList=null,Kt}function ba(R){if(R.uniformsList===null){const Z=R.currentProgram.getUniforms();R.uniformsList=Mu.seqWithValue(Z.seq,R.uniforms)}return R.uniformsList}function ho(R,Z){const ot=Vt.get(R);ot.outputColorSpace=Z.outputColorSpace,ot.batching=Z.batching,ot.batchingColor=Z.batchingColor,ot.instancing=Z.instancing,ot.instancingColor=Z.instancingColor,ot.instancingMorph=Z.instancingMorph,ot.skinning=Z.skinning,ot.morphTargets=Z.morphTargets,ot.morphNormals=Z.morphNormals,ot.morphColors=Z.morphColors,ot.morphTargetsCount=Z.morphTargetsCount,ot.numClippingPlanes=Z.numClippingPlanes,ot.numIntersection=Z.numClipIntersection,ot.vertexAlphas=Z.vertexAlphas,ot.vertexTangents=Z.vertexTangents,ot.toneMapping=Z.toneMapping}function Lu(R,Z,ot,lt,K){Z.isScene!==!0&&(Z=Et),N.resetTextureUnits();const bt=Z.fog,zt=lt.isMeshStandardMaterial?Z.environment:null,Wt=F===null?U.outputColorSpace:F.isXRRenderTarget===!0?F.texture.colorSpace:oo,jt=(lt.isMeshStandardMaterial?J:T).get(lt.envMap||zt),$t=lt.vertexColors===!0&&!!ot.attributes.color&&ot.attributes.color.itemSize===4,Kt=!!ot.attributes.tangent&&(!!lt.normalMap||lt.anisotropy>0),Bt=!!ot.morphAttributes.position,me=!!ot.morphAttributes.normal,Le=!!ot.morphAttributes.color;let He=fr;lt.toneMapped&&(F===null||F.isXRRenderTarget===!0)&&(He=U.toneMapping);const An=ot.morphAttributes.position||ot.morphAttributes.normal||ot.morphAttributes.color,Re=An!==void 0?An.length:0,Yt=Vt.get(lt),Bn=x.state.lights;if(H===!0&&(tt===!0||R!==w)){const Un=R===w&&lt.id===D;Tt.setState(lt,R,Un)}let be=!1;lt.version===Yt.__version?(Yt.needsLights&&Yt.lightsStateVersion!==Bn.state.version||Yt.outputColorSpace!==Wt||K.isBatchedMesh&&Yt.batching===!1||!K.isBatchedMesh&&Yt.batching===!0||K.isBatchedMesh&&Yt.batchingColor===!0&&K.colorTexture===null||K.isBatchedMesh&&Yt.batchingColor===!1&&K.colorTexture!==null||K.isInstancedMesh&&Yt.instancing===!1||!K.isInstancedMesh&&Yt.instancing===!0||K.isSkinnedMesh&&Yt.skinning===!1||!K.isSkinnedMesh&&Yt.skinning===!0||K.isInstancedMesh&&Yt.instancingColor===!0&&K.instanceColor===null||K.isInstancedMesh&&Yt.instancingColor===!1&&K.instanceColor!==null||K.isInstancedMesh&&Yt.instancingMorph===!0&&K.morphTexture===null||K.isInstancedMesh&&Yt.instancingMorph===!1&&K.morphTexture!==null||Yt.envMap!==jt||lt.fog===!0&&Yt.fog!==bt||Yt.numClippingPlanes!==void 0&&(Yt.numClippingPlanes!==Tt.numPlanes||Yt.numIntersection!==Tt.numIntersection)||Yt.vertexAlphas!==$t||Yt.vertexTangents!==Kt||Yt.morphTargets!==Bt||Yt.morphNormals!==me||Yt.morphColors!==Le||Yt.toneMapping!==He||Yt.morphTargetsCount!==Re)&&(be=!0):(be=!0,Yt.__version=lt.version);let on=Yt.currentProgram;be===!0&&(on=Ji(lt,Z,K));let Zn=!1,ln=!1,li=!1;const oe=on.getUniforms(),Kn=Yt.uniforms;if(Rt.useProgram(on.program)&&(Zn=!0,ln=!0,li=!0),lt.id!==D&&(D=lt.id,ln=!0),Zn||w!==R){Rt.buffers.depth.getReversed()?(at.copy(R.projectionMatrix),PT(at),zT(at),oe.setValue(X,"projectionMatrix",at)):oe.setValue(X,"projectionMatrix",R.projectionMatrix),oe.setValue(X,"viewMatrix",R.matrixWorldInverse);const Rn=oe.map.cameraPosition;Rn!==void 0&&Rn.setValue(X,Ct.setFromMatrixPosition(R.matrixWorld)),Jt.logarithmicDepthBuffer&&oe.setValue(X,"logDepthBufFC",2/(Math.log(R.far+1)/Math.LN2)),(lt.isMeshPhongMaterial||lt.isMeshToonMaterial||lt.isMeshLambertMaterial||lt.isMeshBasicMaterial||lt.isMeshStandardMaterial||lt.isShaderMaterial)&&oe.setValue(X,"isOrthographic",R.isOrthographicCamera===!0),w!==R&&(w=R,ln=!0,li=!0)}if(K.isSkinnedMesh){oe.setOptional(X,K,"bindMatrix"),oe.setOptional(X,K,"bindMatrixInverse");const Un=K.skeleton;Un&&(Un.boneTexture===null&&Un.computeBoneTexture(),oe.setValue(X,"boneTexture",Un.boneTexture,N))}K.isBatchedMesh&&(oe.setOptional(X,K,"batchingTexture"),oe.setValue(X,"batchingTexture",K._matricesTexture,N),oe.setOptional(X,K,"batchingIdTexture"),oe.setValue(X,"batchingIdTexture",K._indirectTexture,N),oe.setOptional(X,K,"batchingColorTexture"),K._colorsTexture!==null&&oe.setValue(X,"batchingColorTexture",K._colorsTexture,N));const Aa=ot.morphAttributes;if((Aa.position!==void 0||Aa.normal!==void 0||Aa.color!==void 0)&&ie.update(K,ot,on),(ln||Yt.receiveShadow!==K.receiveShadow)&&(Yt.receiveShadow=K.receiveShadow,oe.setValue(X,"receiveShadow",K.receiveShadow)),lt.isMeshGouraudMaterial&&lt.envMap!==null&&(Kn.envMap.value=jt,Kn.flipEnvMap.value=jt.isCubeTexture&&jt.isRenderTargetTexture===!1?-1:1),lt.isMeshStandardMaterial&&lt.envMap===null&&Z.environment!==null&&(Kn.envMapIntensity.value=Z.environmentIntensity),ln&&(oe.setValue(X,"toneMappingExposure",U.toneMappingExposure),Yt.needsLights&&yl(Kn,li),bt&&lt.fog===!0&&Lt.refreshFogUniforms(Kn,bt),Lt.refreshMaterialUniforms(Kn,lt,j,it,x.state.transmissionRenderTarget[R.id]),Mu.upload(X,ba(Yt),Kn,N)),lt.isShaderMaterial&&lt.uniformsNeedUpdate===!0&&(Mu.upload(X,ba(Yt),Kn,N),lt.uniformsNeedUpdate=!1),lt.isSpriteMaterial&&oe.setValue(X,"center",K.center),oe.setValue(X,"modelViewMatrix",K.modelViewMatrix),oe.setValue(X,"normalMatrix",K.normalMatrix),oe.setValue(X,"modelMatrix",K.matrixWorld),lt.isShaderMaterial||lt.isRawShaderMaterial){const Un=lt.uniformsGroups;for(let Rn=0,Nn=Un.length;Rn<Nn;Rn++){const Ml=Un[Rn];V.update(Ml,on),V.bind(Ml,on)}}return on}function yl(R,Z){R.ambientLightColor.needsUpdate=Z,R.lightProbe.needsUpdate=Z,R.directionalLights.needsUpdate=Z,R.directionalLightShadows.needsUpdate=Z,R.pointLights.needsUpdate=Z,R.pointLightShadows.needsUpdate=Z,R.spotLights.needsUpdate=Z,R.spotLightShadows.needsUpdate=Z,R.rectAreaLights.needsUpdate=Z,R.hemisphereLights.needsUpdate=Z}function po(R){return R.isMeshLambertMaterial||R.isMeshToonMaterial||R.isMeshPhongMaterial||R.isMeshStandardMaterial||R.isShadowMaterial||R.isShaderMaterial&&R.lights===!0}this.getActiveCubeFace=function(){return G},this.getActiveMipmapLevel=function(){return O},this.getRenderTarget=function(){return F},this.setRenderTargetTextures=function(R,Z,ot){Vt.get(R.texture).__webglTexture=Z,Vt.get(R.depthTexture).__webglTexture=ot;const lt=Vt.get(R);lt.__hasExternalTextures=!0,lt.__autoAllocateDepthBuffer=ot===void 0,lt.__autoAllocateDepthBuffer||ae.has("WEBGL_multisampled_render_to_texture")===!0&&(console.warn("THREE.WebGLRenderer: Render-to-texture extension was disabled because an external texture was provided"),lt.__useRenderToTexture=!1)},this.setRenderTargetFramebuffer=function(R,Z){const ot=Vt.get(R);ot.__webglFramebuffer=Z,ot.__useDefaultFramebuffer=Z===void 0},this.setRenderTarget=function(R,Z=0,ot=0){F=R,G=Z,O=ot;let lt=!0,K=null,bt=!1,zt=!1;if(R){const jt=Vt.get(R);if(jt.__useDefaultFramebuffer!==void 0)Rt.bindFramebuffer(X.FRAMEBUFFER,null),lt=!1;else if(jt.__webglFramebuffer===void 0)N.setupRenderTarget(R);else if(jt.__hasExternalTextures)N.rebindTextures(R,Vt.get(R.texture).__webglTexture,Vt.get(R.depthTexture).__webglTexture);else if(R.depthBuffer){const Bt=R.depthTexture;if(jt.__boundDepthTexture!==Bt){if(Bt!==null&&Vt.has(Bt)&&(R.width!==Bt.image.width||R.height!==Bt.image.height))throw new Error("WebGLRenderTarget: Attached DepthTexture is initialized to the incorrect size.");N.setupDepthRenderbuffer(R)}}const $t=R.texture;($t.isData3DTexture||$t.isDataArrayTexture||$t.isCompressedArrayTexture)&&(zt=!0);const Kt=Vt.get(R).__webglFramebuffer;R.isWebGLCubeRenderTarget?(Array.isArray(Kt[Z])?K=Kt[Z][ot]:K=Kt[Z],bt=!0):R.samples>0&&N.useMultisampledRTT(R)===!1?K=Vt.get(R).__webglMultisampledFramebuffer:Array.isArray(Kt)?K=Kt[ot]:K=Kt,B.copy(R.viewport),ut.copy(R.scissor),ct=R.scissorTest}else B.copy(Gt).multiplyScalar(j).floor(),ut.copy(ne).multiplyScalar(j).floor(),ct=Dt;if(Rt.bindFramebuffer(X.FRAMEBUFFER,K)&&lt&&Rt.drawBuffers(R,K),Rt.viewport(B),Rt.scissor(ut),Rt.setScissorTest(ct),bt){const jt=Vt.get(R.texture);X.framebufferTexture2D(X.FRAMEBUFFER,X.COLOR_ATTACHMENT0,X.TEXTURE_CUBE_MAP_POSITIVE_X+Z,jt.__webglTexture,ot)}else if(zt){const jt=Vt.get(R.texture),$t=Z||0;X.framebufferTextureLayer(X.FRAMEBUFFER,X.COLOR_ATTACHMENT0,jt.__webglTexture,ot||0,$t)}D=-1},this.readRenderTargetPixels=function(R,Z,ot,lt,K,bt,zt){if(!(R&&R.isWebGLRenderTarget)){console.error("THREE.WebGLRenderer.readRenderTargetPixels: renderTarget is not THREE.WebGLRenderTarget.");return}let Wt=Vt.get(R).__webglFramebuffer;if(R.isWebGLCubeRenderTarget&&zt!==void 0&&(Wt=Wt[zt]),Wt){Rt.bindFramebuffer(X.FRAMEBUFFER,Wt);try{const jt=R.texture,$t=jt.format,Kt=jt.type;if(!Jt.textureFormatReadable($t)){console.error("THREE.WebGLRenderer.readRenderTargetPixels: renderTarget is not in RGBA or implementation defined format.");return}if(!Jt.textureTypeReadable(Kt)){console.error("THREE.WebGLRenderer.readRenderTargetPixels: renderTarget is not in UnsignedByteType or implementation defined type.");return}Z>=0&&Z<=R.width-lt&&ot>=0&&ot<=R.height-K&&X.readPixels(Z,ot,lt,K,le.convert($t),le.convert(Kt),bt)}finally{const jt=F!==null?Vt.get(F).__webglFramebuffer:null;Rt.bindFramebuffer(X.FRAMEBUFFER,jt)}}},this.readRenderTargetPixelsAsync=async function(R,Z,ot,lt,K,bt,zt){if(!(R&&R.isWebGLRenderTarget))throw new Error("THREE.WebGLRenderer.readRenderTargetPixels: renderTarget is not THREE.WebGLRenderTarget.");let Wt=Vt.get(R).__webglFramebuffer;if(R.isWebGLCubeRenderTarget&&zt!==void 0&&(Wt=Wt[zt]),Wt){const jt=R.texture,$t=jt.format,Kt=jt.type;if(!Jt.textureFormatReadable($t))throw new Error("THREE.WebGLRenderer.readRenderTargetPixelsAsync: renderTarget is not in RGBA or implementation defined format.");if(!Jt.textureTypeReadable(Kt))throw new Error("THREE.WebGLRenderer.readRenderTargetPixelsAsync: renderTarget is not in UnsignedByteType or implementation defined type.");if(Z>=0&&Z<=R.width-lt&&ot>=0&&ot<=R.height-K){Rt.bindFramebuffer(X.FRAMEBUFFER,Wt);const Bt=X.createBuffer();X.bindBuffer(X.PIXEL_PACK_BUFFER,Bt),X.bufferData(X.PIXEL_PACK_BUFFER,bt.byteLength,X.STREAM_READ),X.readPixels(Z,ot,lt,K,le.convert($t),le.convert(Kt),0);const me=F!==null?Vt.get(F).__webglFramebuffer:null;Rt.bindFramebuffer(X.FRAMEBUFFER,me);const Le=X.fenceSync(X.SYNC_GPU_COMMANDS_COMPLETE,0);return X.flush(),await OT(X,Le,4),X.bindBuffer(X.PIXEL_PACK_BUFFER,Bt),X.getBufferSubData(X.PIXEL_PACK_BUFFER,0,bt),X.deleteBuffer(Bt),X.deleteSync(Le),bt}else throw new Error("THREE.WebGLRenderer.readRenderTargetPixelsAsync: requested read bounds are out of range.")}},this.copyFramebufferToTexture=function(R,Z=null,ot=0){R.isTexture!==!0&&(hl("WebGLRenderer: copyFramebufferToTexture function signature has changed."),Z=arguments[0]||null,R=arguments[1]);const lt=Math.pow(2,-ot),K=Math.floor(R.image.width*lt),bt=Math.floor(R.image.height*lt),zt=Z!==null?Z.x:0,Wt=Z!==null?Z.y:0;N.setTexture2D(R,0),X.copyTexSubImage2D(X.TEXTURE_2D,ot,0,0,zt,Wt,K,bt),Rt.unbindTexture()},this.copyTextureToTexture=function(R,Z,ot=null,lt=null,K=0){R.isTexture!==!0&&(hl("WebGLRenderer: copyTextureToTexture function signature has changed."),lt=arguments[0]||null,R=arguments[1],Z=arguments[2],K=arguments[3]||0,ot=null);let bt,zt,Wt,jt,$t,Kt,Bt,me,Le;const He=R.isCompressedTexture?R.mipmaps[K]:R.image;ot!==null?(bt=ot.max.x-ot.min.x,zt=ot.max.y-ot.min.y,Wt=ot.isBox3?ot.max.z-ot.min.z:1,jt=ot.min.x,$t=ot.min.y,Kt=ot.isBox3?ot.min.z:0):(bt=He.width,zt=He.height,Wt=He.depth||1,jt=0,$t=0,Kt=0),lt!==null?(Bt=lt.x,me=lt.y,Le=lt.z):(Bt=0,me=0,Le=0);const An=le.convert(Z.format),Re=le.convert(Z.type);let Yt;Z.isData3DTexture?(N.setTexture3D(Z,0),Yt=X.TEXTURE_3D):Z.isDataArrayTexture||Z.isCompressedArrayTexture?(N.setTexture2DArray(Z,0),Yt=X.TEXTURE_2D_ARRAY):(N.setTexture2D(Z,0),Yt=X.TEXTURE_2D),X.pixelStorei(X.UNPACK_FLIP_Y_WEBGL,Z.flipY),X.pixelStorei(X.UNPACK_PREMULTIPLY_ALPHA_WEBGL,Z.premultiplyAlpha),X.pixelStorei(X.UNPACK_ALIGNMENT,Z.unpackAlignment);const Bn=X.getParameter(X.UNPACK_ROW_LENGTH),be=X.getParameter(X.UNPACK_IMAGE_HEIGHT),on=X.getParameter(X.UNPACK_SKIP_PIXELS),Zn=X.getParameter(X.UNPACK_SKIP_ROWS),ln=X.getParameter(X.UNPACK_SKIP_IMAGES);X.pixelStorei(X.UNPACK_ROW_LENGTH,He.width),X.pixelStorei(X.UNPACK_IMAGE_HEIGHT,He.height),X.pixelStorei(X.UNPACK_SKIP_PIXELS,jt),X.pixelStorei(X.UNPACK_SKIP_ROWS,$t),X.pixelStorei(X.UNPACK_SKIP_IMAGES,Kt);const li=R.isDataArrayTexture||R.isData3DTexture,oe=Z.isDataArrayTexture||Z.isData3DTexture;if(R.isRenderTargetTexture||R.isDepthTexture){const Kn=Vt.get(R),Aa=Vt.get(Z),Un=Vt.get(Kn.__renderTarget),Rn=Vt.get(Aa.__renderTarget);Rt.bindFramebuffer(X.READ_FRAMEBUFFER,Un.__webglFramebuffer),Rt.bindFramebuffer(X.DRAW_FRAMEBUFFER,Rn.__webglFramebuffer);for(let Nn=0;Nn<Wt;Nn++)li&&X.framebufferTextureLayer(X.READ_FRAMEBUFFER,X.COLOR_ATTACHMENT0,Vt.get(R).__webglTexture,K,Kt+Nn),R.isDepthTexture?(oe&&X.framebufferTextureLayer(X.DRAW_FRAMEBUFFER,X.COLOR_ATTACHMENT0,Vt.get(Z).__webglTexture,K,Le+Nn),X.blitFramebuffer(jt,$t,bt,zt,Bt,me,bt,zt,X.DEPTH_BUFFER_BIT,X.NEAREST)):oe?X.copyTexSubImage3D(Yt,K,Bt,me,Le+Nn,jt,$t,bt,zt):X.copyTexSubImage2D(Yt,K,Bt,me,Le+Nn,jt,$t,bt,zt);Rt.bindFramebuffer(X.READ_FRAMEBUFFER,null),Rt.bindFramebuffer(X.DRAW_FRAMEBUFFER,null)}else oe?R.isDataTexture||R.isData3DTexture?X.texSubImage3D(Yt,K,Bt,me,Le,bt,zt,Wt,An,Re,He.data):Z.isCompressedArrayTexture?X.compressedTexSubImage3D(Yt,K,Bt,me,Le,bt,zt,Wt,An,He.data):X.texSubImage3D(Yt,K,Bt,me,Le,bt,zt,Wt,An,Re,He):R.isDataTexture?X.texSubImage2D(X.TEXTURE_2D,K,Bt,me,bt,zt,An,Re,He.data):R.isCompressedTexture?X.compressedTexSubImage2D(X.TEXTURE_2D,K,Bt,me,He.width,He.height,An,He.data):X.texSubImage2D(X.TEXTURE_2D,K,Bt,me,bt,zt,An,Re,He);X.pixelStorei(X.UNPACK_ROW_LENGTH,Bn),X.pixelStorei(X.UNPACK_IMAGE_HEIGHT,be),X.pixelStorei(X.UNPACK_SKIP_PIXELS,on),X.pixelStorei(X.UNPACK_SKIP_ROWS,Zn),X.pixelStorei(X.UNPACK_SKIP_IMAGES,ln),K===0&&Z.generateMipmaps&&X.generateMipmap(Yt),Rt.unbindTexture()},this.copyTextureToTexture3D=function(R,Z,ot=null,lt=null,K=0){return R.isTexture!==!0&&(hl("WebGLRenderer: copyTextureToTexture3D function signature has changed."),ot=arguments[0]||null,lt=arguments[1]||null,R=arguments[2],Z=arguments[3],K=arguments[4]||0),hl('WebGLRenderer: copyTextureToTexture3D function has been deprecated. Use "copyTextureToTexture" instead.'),this.copyTextureToTexture(R,Z,ot,lt,K)},this.initRenderTarget=function(R){Vt.get(R).__webglFramebuffer===void 0&&N.setupRenderTarget(R)},this.initTexture=function(R){R.isCubeTexture?N.setTextureCube(R,0):R.isData3DTexture?N.setTexture3D(R,0):R.isDataArrayTexture||R.isCompressedArrayTexture?N.setTexture2DArray(R,0):N.setTexture2D(R,0),Rt.unbindTexture()},this.resetState=function(){G=0,O=0,F=null,Rt.reset(),Ie.reset()},typeof __THREE_DEVTOOLS__<"u"&&__THREE_DEVTOOLS__.dispatchEvent(new CustomEvent("observe",{detail:this}))}get coordinateSystem(){return ya}get outputColorSpace(){return this._outputColorSpace}set outputColorSpace(e){this._outputColorSpace=e;const i=this.getContext();i.drawingBufferColorspace=Ce._getDrawingBufferColorSpace(e),i.unpackColorSpace=Ce._getUnpackColorSpace()}}class YC extends Tn{constructor(){super(),this.isScene=!0,this.type="Scene",this.background=null,this.environment=null,this.fog=null,this.backgroundBlurriness=0,this.backgroundIntensity=1,this.backgroundRotation=new Zi,this.environmentIntensity=1,this.environmentRotation=new Zi,this.overrideMaterial=null,typeof __THREE_DEVTOOLS__<"u"&&__THREE_DEVTOOLS__.dispatchEvent(new CustomEvent("observe",{detail:this}))}copy(e,i){return super.copy(e,i),e.background!==null&&(this.background=e.background.clone()),e.environment!==null&&(this.environment=e.environment.clone()),e.fog!==null&&(this.fog=e.fog.clone()),this.backgroundBlurriness=e.backgroundBlurriness,this.backgroundIntensity=e.backgroundIntensity,this.backgroundRotation.copy(e.backgroundRotation),this.environmentIntensity=e.environmentIntensity,this.environmentRotation.copy(e.environmentRotation),e.overrideMaterial!==null&&(this.overrideMaterial=e.overrideMaterial.clone()),this.matrixAutoUpdate=e.matrixAutoUpdate,this}toJSON(e){const i=super.toJSON(e);return this.fog!==null&&(i.object.fog=this.fog.toJSON()),this.backgroundBlurriness>0&&(i.object.backgroundBlurriness=this.backgroundBlurriness),this.backgroundIntensity!==1&&(i.object.backgroundIntensity=this.backgroundIntensity),i.object.backgroundRotation=this.backgroundRotation.toArray(),this.environmentIntensity!==1&&(i.object.environmentIntensity=this.environmentIntensity),i.object.environmentRotation=this.environmentRotation.toArray(),i}}class Nu extends co{static get type(){return"LineBasicMaterial"}constructor(e){super(),this.isLineBasicMaterial=!0,this.color=new Ee(16777215),this.map=null,this.linewidth=1,this.linecap="round",this.linejoin="round",this.fog=!0,this.setValues(e)}copy(e){return super.copy(e),this.color.copy(e.color),this.map=e.map,this.linewidth=e.linewidth,this.linecap=e.linecap,this.linejoin=e.linejoin,this.fog=e.fog,this}}const bu=new rt,Au=new rt,_x=new We,fl=new qp,pu=new wu,Yd=new rt,vx=new rt;class WC extends Tn{constructor(e=new yi,i=new Nu){super(),this.isLine=!0,this.type="Line",this.geometry=e,this.material=i,this.updateMorphTargets()}copy(e,i){return super.copy(e,i),this.material=Array.isArray(e.material)?e.material.slice():e.material,this.geometry=e.geometry,this}computeLineDistances(){const e=this.geometry;if(e.index===null){const i=e.attributes.position,s=[0];for(let l=1,f=i.count;l<f;l++)bu.fromBufferAttribute(i,l-1),Au.fromBufferAttribute(i,l),s[l]=s[l-1],s[l]+=bu.distanceTo(Au);e.setAttribute("lineDistance",new jn(s,1))}else console.warn("THREE.Line.computeLineDistances(): Computation only possible with non-indexed BufferGeometry.");return this}raycast(e,i){const s=this.geometry,l=this.matrixWorld,f=e.params.Line.threshold,h=s.drawRange;if(s.boundingSphere===null&&s.computeBoundingSphere(),pu.copy(s.boundingSphere),pu.applyMatrix4(l),pu.radius+=f,e.ray.intersectsSphere(pu)===!1)return;_x.copy(l).invert(),fl.copy(e.ray).applyMatrix4(_x);const d=f/((this.scale.x+this.scale.y+this.scale.z)/3),p=d*d,_=this.isLineSegments?2:1,v=s.index,S=s.attributes.position;if(v!==null){const M=Math.max(0,h.start),b=Math.min(v.count,h.start+h.count);for(let C=M,y=b-1;C<y;C+=_){const x=v.getX(C),z=v.getX(C+1),P=mu(this,e,fl,p,x,z);P&&i.push(P)}if(this.isLineLoop){const C=v.getX(b-1),y=v.getX(M),x=mu(this,e,fl,p,C,y);x&&i.push(x)}}else{const M=Math.max(0,h.start),b=Math.min(S.count,h.start+h.count);for(let C=M,y=b-1;C<y;C+=_){const x=mu(this,e,fl,p,C,C+1);x&&i.push(x)}if(this.isLineLoop){const C=mu(this,e,fl,p,b-1,M);C&&i.push(C)}}}updateMorphTargets(){const i=this.geometry.morphAttributes,s=Object.keys(i);if(s.length>0){const l=i[s[0]];if(l!==void 0){this.morphTargetInfluences=[],this.morphTargetDictionary={};for(let f=0,h=l.length;f<h;f++){const d=l[f].name||String(f);this.morphTargetInfluences.push(0),this.morphTargetDictionary[d]=f}}}}}function mu(o,e,i,s,l,f){const h=o.geometry.attributes.position;if(bu.fromBufferAttribute(h,l),Au.fromBufferAttribute(h,f),i.distanceSqToSegment(bu,Au,Yd,vx)>s)return;Yd.applyMatrix4(o.matrixWorld);const p=e.ray.origin.distanceTo(Yd);if(!(p<e.near||p>e.far))return{distance:p,point:vx.clone().applyMatrix4(o.matrixWorld),index:l,face:null,faceIndex:null,barycoord:null,object:o}}const xx=new rt,Sx=new rt;class Kp extends WC{constructor(e,i){super(e,i),this.isLineSegments=!0,this.type="LineSegments"}computeLineDistances(){const e=this.geometry;if(e.index===null){const i=e.attributes.position,s=[];for(let l=0,f=i.count;l<f;l+=2)xx.fromBufferAttribute(i,l),Sx.fromBufferAttribute(i,l+1),s[l]=l===0?0:s[l-1],s[l+1]=s[l]+xx.distanceTo(Sx);e.setAttribute("lineDistance",new jn(s,1))}else console.warn("THREE.LineSegments.computeLineDistances(): Computation only possible with non-indexed BufferGeometry.");return this}}class yx extends co{static get type(){return"MeshStandardMaterial"}constructor(e){super(),this.isMeshStandardMaterial=!0,this.defines={STANDARD:""},this.color=new Ee(16777215),this.roughness=1,this.metalness=0,this.map=null,this.lightMap=null,this.lightMapIntensity=1,this.aoMap=null,this.aoMapIntensity=1,this.emissive=new Ee(0),this.emissiveIntensity=1,this.emissiveMap=null,this.bumpMap=null,this.bumpScale=1,this.normalMap=null,this.normalMapType=Yx,this.normalScale=new Ue(1,1),this.displacementMap=null,this.displacementScale=1,this.displacementBias=0,this.roughnessMap=null,this.metalnessMap=null,this.alphaMap=null,this.envMap=null,this.envMapRotation=new Zi,this.envMapIntensity=1,this.wireframe=!1,this.wireframeLinewidth=1,this.wireframeLinecap="round",this.wireframeLinejoin="round",this.flatShading=!1,this.fog=!0,this.setValues(e)}copy(e){return super.copy(e),this.defines={STANDARD:""},this.color.copy(e.color),this.roughness=e.roughness,this.metalness=e.metalness,this.map=e.map,this.lightMap=e.lightMap,this.lightMapIntensity=e.lightMapIntensity,this.aoMap=e.aoMap,this.aoMapIntensity=e.aoMapIntensity,this.emissive.copy(e.emissive),this.emissiveMap=e.emissiveMap,this.emissiveIntensity=e.emissiveIntensity,this.bumpMap=e.bumpMap,this.bumpScale=e.bumpScale,this.normalMap=e.normalMap,this.normalMapType=e.normalMapType,this.normalScale.copy(e.normalScale),this.displacementMap=e.displacementMap,this.displacementScale=e.displacementScale,this.displacementBias=e.displacementBias,this.roughnessMap=e.roughnessMap,this.metalnessMap=e.metalnessMap,this.alphaMap=e.alphaMap,this.envMap=e.envMap,this.envMapRotation.copy(e.envMapRotation),this.envMapIntensity=e.envMapIntensity,this.wireframe=e.wireframe,this.wireframeLinewidth=e.wireframeLinewidth,this.wireframeLinecap=e.wireframeLinecap,this.wireframeLinejoin=e.wireframeLinejoin,this.flatShading=e.flatShading,this.fog=e.fog,this}}class uS extends Tn{constructor(e,i=1){super(),this.isLight=!0,this.type="Light",this.color=new Ee(e),this.intensity=i}dispose(){}copy(e,i){return super.copy(e,i),this.color.copy(e.color),this.intensity=e.intensity,this}toJSON(e){const i=super.toJSON(e);return i.object.color=this.color.getHex(),i.object.intensity=this.intensity,this.groundColor!==void 0&&(i.object.groundColor=this.groundColor.getHex()),this.distance!==void 0&&(i.object.distance=this.distance),this.angle!==void 0&&(i.object.angle=this.angle),this.decay!==void 0&&(i.object.decay=this.decay),this.penumbra!==void 0&&(i.object.penumbra=this.penumbra),this.shadow!==void 0&&(i.object.shadow=this.shadow.toJSON()),this.target!==void 0&&(i.object.target=this.target.uuid),i}}const Wd=new We,Mx=new rt,Ex=new rt;class jC{constructor(e){this.camera=e,this.intensity=1,this.bias=0,this.normalBias=0,this.radius=1,this.blurSamples=8,this.mapSize=new Ue(512,512),this.map=null,this.mapPass=null,this.matrix=new We,this.autoUpdate=!0,this.needsUpdate=!1,this._frustum=new jp,this._frameExtents=new Ue(1,1),this._viewportCount=1,this._viewports=[new Je(0,0,1,1)]}getViewportCount(){return this._viewportCount}getFrustum(){return this._frustum}updateMatrices(e){const i=this.camera,s=this.matrix;Mx.setFromMatrixPosition(e.matrixWorld),i.position.copy(Mx),Ex.setFromMatrixPosition(e.target.matrixWorld),i.lookAt(Ex),i.updateMatrixWorld(),Wd.multiplyMatrices(i.projectionMatrix,i.matrixWorldInverse),this._frustum.setFromProjectionMatrix(Wd),s.set(.5,0,0,.5,0,.5,0,.5,0,0,.5,.5,0,0,0,1),s.multiply(Wd)}getViewport(e){return this._viewports[e]}getFrameExtents(){return this._frameExtents}dispose(){this.map&&this.map.dispose(),this.mapPass&&this.mapPass.dispose()}copy(e){return this.camera=e.camera.clone(),this.intensity=e.intensity,this.bias=e.bias,this.radius=e.radius,this.mapSize.copy(e.mapSize),this}clone(){return new this.constructor().copy(this)}toJSON(){const e={};return this.intensity!==1&&(e.intensity=this.intensity),this.bias!==0&&(e.bias=this.bias),this.normalBias!==0&&(e.normalBias=this.normalBias),this.radius!==1&&(e.radius=this.radius),(this.mapSize.x!==512||this.mapSize.y!==512)&&(e.mapSize=this.mapSize.toArray()),e.camera=this.camera.toJSON(!1).object,delete e.camera.matrix,e}}class ZC extends jC{constructor(){super(new aS(-5,5,5,-5,.5,500)),this.isDirectionalLightShadow=!0}}class KC extends uS{constructor(e,i){super(e,i),this.isDirectionalLight=!0,this.type="DirectionalLight",this.position.copy(Tn.DEFAULT_UP),this.updateMatrix(),this.target=new Tn,this.shadow=new ZC}dispose(){this.shadow.dispose()}copy(e){return super.copy(e),this.target=e.target.clone(),this.shadow=e.shadow.clone(),this}}class QC extends uS{constructor(e,i){super(e,i),this.isAmbientLight=!0,this.type="AmbientLight"}}const Tx=new We;class JC{constructor(e,i,s=0,l=1/0){this.ray=new qp(e,i),this.near=s,this.far=l,this.camera=null,this.layers=new Yp,this.params={Mesh:{},Line:{threshold:1},LOD:{},Points:{threshold:1},Sprite:{}}}set(e,i){this.ray.set(e,i)}setFromCamera(e,i){i.isPerspectiveCamera?(this.ray.origin.setFromMatrixPosition(i.matrixWorld),this.ray.direction.set(e.x,e.y,.5).unproject(i).sub(this.ray.origin).normalize(),this.camera=i):i.isOrthographicCamera?(this.ray.origin.set(e.x,e.y,(i.near+i.far)/(i.near-i.far)).unproject(i),this.ray.direction.set(0,0,-1).transformDirection(i.matrixWorld),this.camera=i):console.error("THREE.Raycaster: Unsupported camera type: "+i.type)}setFromXRController(e){return Tx.identity().extractRotation(e.matrixWorld),this.ray.origin.setFromMatrixPosition(e.matrixWorld),this.ray.direction.set(0,0,-1).applyMatrix4(Tx),this}intersectObject(e,i=!0,s=[]){return zp(e,this,s,i),s.sort(bx),s}intersectObjects(e,i=!0,s=[]){for(let l=0,f=e.length;l<f;l++)zp(e[l],this,s,i);return s.sort(bx),s}}function bx(o,e){return o.distance-e.distance}function zp(o,e,i,s){let l=!0;if(o.layers.test(e.layers)&&o.raycast(e,i)===!1&&(l=!1),l===!0&&s===!0){const f=o.children;for(let h=0,d=f.length;h<d;h++)zp(f[h],e,i,!0)}}class $C extends Kp{constructor(e=10,i=10,s=4473924,l=8947848){s=new Ee(s),l=new Ee(l);const f=i/2,h=e/i,d=e/2,p=[],_=[];for(let S=0,M=0,b=-d;S<=i;S++,b+=h){p.push(-d,0,b,d,0,b),p.push(b,0,-d,b,0,d);const C=S===f?s:l;C.toArray(_,M),M+=3,C.toArray(_,M),M+=3,C.toArray(_,M),M+=3,C.toArray(_,M),M+=3}const v=new yi;v.setAttribute("position",new jn(p,3)),v.setAttribute("color",new jn(_,3));const g=new Nu({vertexColors:!0,toneMapped:!1});super(v,g),this.type="GridHelper"}dispose(){this.geometry.dispose(),this.material.dispose()}}class t2 extends Kp{constructor(e=1){const i=[0,0,0,e,0,0,0,0,0,0,e,0,0,0,0,0,0,e],s=[1,0,0,1,.6,0,0,1,0,.6,1,0,0,0,1,0,.6,1],l=new yi;l.setAttribute("position",new jn(i,3)),l.setAttribute("color",new jn(s,3));const f=new Nu({vertexColors:!0,toneMapped:!1});super(l,f),this.type="AxesHelper"}setColors(e,i,s){const l=new Ee,f=this.geometry.attributes.color.array;return l.set(e),l.toArray(f,0),l.toArray(f,3),l.set(i),l.toArray(f,6),l.toArray(f,9),l.set(s),l.toArray(f,12),l.toArray(f,15),this.geometry.attributes.color.needsUpdate=!0,this}dispose(){this.geometry.dispose(),this.material.dispose()}}typeof __THREE_DEVTOOLS__<"u"&&__THREE_DEVTOOLS__.dispatchEvent(new CustomEvent("register",{detail:{revision:Bp}}));typeof window<"u"&&(window.__THREE__?console.warn("WARNING: Multiple instances of Three.js being imported."):window.__THREE__=Bp);function Ax(o,e,i){return{positions:o.positions,normals:o.normals,indices:o.indices,triangleFaceIds:e,edgePolylines:i}}function e2(o){const e=o.main_solid_mesh;return{positions:e.positions,normals:e.normals,indices:e.indices,triangleFaceIds:e.triangle_face_ids,edgePolylines:e.edge_polylines}}function n2(o,e){if(e&&e.positions.length>0){const s=e.ghost;return{origin:"binary",main:Ax(e,e.triangleFaceIds,e.edgePolylines),ghost:s&&s.positions.length>0?Ax(s,[],[]):null}}if(!o)return null;const i=o.ghost_tool_mesh;return{origin:"json",main:e2(o),ghost:i?{positions:i.positions,normals:i.normals,indices:i.indices,triangleFaceIds:i.triangle_face_ids,edgePolylines:i.edge_polylines}:null}}function i2(o,e){const i=Math.max(.1,e);if(i>=.999999)return o;const s=Float32Array.from(o);for(let l=2;l<s.length;l+=3)s[l]*=i;return s}function a2(){const o=[];return{track(e){return o.push(e),e},disposeAll(){const e=o.length;for(const i of o)i.dispose();return o.length=0,e}}}function r2(o,e,i){const[s,l,f]=e;let h="+Z";return Math.abs(s)>=Math.abs(l)&&Math.abs(s)>=Math.abs(f)?h=s>=0?"+X":"-X":Math.abs(l)>=Math.abs(s)&&Math.abs(l)>=Math.abs(f)?h=l>=0?"+Y":"-Y":h=f>=0?"+Z":"-Z",`faces(normal ~ ${h} && from_feature("${i}"))`}function Rx(o,e){return o instanceof Float32Array?new oi(o,e):new jn(o,e)}function s2(o){return o instanceof Uint32Array?new oi(o,1):new Wp(Array.from(o),1)}function Cx(o,e){const i=new yi;return i.setAttribute("position",Rx(i2(o.positions,e),3)),i.setAttribute("normal",Rx(o.normals,3)),i.setIndex(s2(o.indices)),i.computeVertexNormals(),i}const o2=()=>{const o=Ze.useRef(null),{steps:e,activeStepIndex:i,growthProgress:s,showGhostVolumes:l,showZebraStripes:f,sectionCutZ:h,hoveredFaceId:d,selectedFaceIds:p,spatialAnchors:_,sketchMode:v,activeDecodedMesh:g,activeDecodedMeshStepIndex:S,meshLoading:M,meshLoadError:b,loadBinaryMeshForStep:C,refreshSpatialAnchors:y,setHoveredFaceId:x,toggleSelectedFaceId:z,addSpatialAnchor:P}=Ea(),[U,nt]=Ze.useState([]),G=Ze.useRef(!1),O=Ze.useRef({active:!1,mode:"orbit",startX:0,startY:0,lastX:0,lastY:0,moved:!1}),F=Ze.useRef({radius:250,theta:-.78,phi:.98,target:new rt(60,40,25)}),D=Ze.useRef(null),w=Ze.useRef(null),B=Ze.useRef(null),ut=Ze.useRef(null),ct=Ze.useRef(new JC),gt=Ze.useRef(null),st=e[i],q=S===i?g:null;Ze.useEffect(()=>{y()},[y]),Ze.useEffect(()=>{st&&C(i)},[st,i,C]);const it=()=>{const Dt=B.current,A=D.current,H=w.current;if(!Dt)return;const tt=F.current;if(v)Dt.position.set(tt.target.x,tt.target.y,tt.target.z+tt.radius),Dt.up.set(0,1,0);else{const at=Math.sin(tt.phi);Dt.position.set(tt.target.x+tt.radius*at*Math.cos(tt.theta),tt.target.y+tt.radius*at*Math.sin(tt.theta),tt.target.z+tt.radius*Math.cos(tt.phi)),Dt.up.set(0,0,1)}Dt.lookAt(tt.target),A&&H&&A.render(H,Dt)};Ze.useEffect(()=>{const Dt=o.current;if(!Dt)return;const A=Dt.clientWidth||720,H=Dt.clientHeight||480,tt=new YC;tt.background=new Ee(725280);const at=new Si(42,A/H,.5,2500);B.current=at,w.current=tt;const Mt=new qC({antialias:!0});Mt.setSize(A,H),Mt.localClippingEnabled=!0,D.current=Mt,Dt.innerHTML="",Dt.appendChild(Mt.domElement);const Ct=new $C(300,30,3359061,1976635);Ct.rotation.x=Math.PI/2,tt.add(Ct);const Ut=new t2(65);tt.add(Ut);const Et=new KC(16777215,1.35);Et.position.set(120,-100,200),tt.add(Et),tt.add(new QC(9741240,.55));const At=new or(new rt(0,0,-1),h);ut.current=null,gt.current=null;const pe=n2(st,q),X=a2();if(pe){const $e=X.track(Cx(pe.main,s));gt.current=pe.main.triangleFaceIds;const ae=X.track(new yx({color:f?14870768:d!==null?2282478:p.length>0?16096779:9741240,metalness:f?.9:.45,roughness:f?.1:.35,wireframe:f,clippingPlanes:[At]})),Jt=new Li($e,ae);ut.current=Jt,tt.add(Jt);const Rt=pe.main.edgePolylines;if(Rt.length>=7){const he=Math.floor(Rt.length/7),Vt=new Float32Array(he*6);for(let J=0,pt=0;pt<Vt.length;J+=7,pt+=6)Vt[pt]=Rt[J],Vt[pt+1]=Rt[J+1],Vt[pt+2]=Rt[J+2]*Math.max(.1,s),Vt[pt+3]=Rt[J+3],Vt[pt+4]=Rt[J+4],Vt[pt+5]=Rt[J+5]*Math.max(.1,s);const N=X.track(new yi);N.setAttribute("position",new oi(Vt,3));const T=new Kp(N,X.track(new Nu({color:988970})));tt.add(T)}if(l&&pe.ghost){const he=X.track(Cx(pe.ghost,s)),Vt=X.track(new yx({color:16007006,transparent:!0,opacity:.45,depthWrite:!1}));tt.add(new Li(he,Vt))}}return it(),()=>{ut.current=null,gt.current=null,X.disposeAll(),Mt.dispose()}},[st,q,s,l,f,h,d,p,v]);const j=Dt=>{var X;const A=o.current,H=B.current,tt=ut.current;if(!A||!H||!tt||!st)return{faceId:null,point:null};const at=A.getBoundingClientRect(),Mt=new Ue((Dt.clientX-at.left)/Math.max(1,at.width)*2-1,-((Dt.clientY-at.top)/Math.max(1,at.height))*2+1);ct.current.setFromCamera(Mt,H);const Ct=ct.current.intersectObject(tt,!1);if(Ct.length===0)return{faceId:null,point:null};const Ut=Ct[0],Et=Ut.faceIndex??-1,At=gt.current??st.main_solid_mesh.triangle_face_ids;return{faceId:Et>=0&&Et<At.length?At[Et]:((X=st.faces[0])==null?void 0:X.face_id)??null,point:[Ut.point.x,Ut.point.y,Ut.point.z]}},St=Dt=>{if(Dt.altKey){G.current=!0;const H=j(Dt).point??[Dt.nativeEvent.offsetX*.25,Dt.nativeEvent.offsetY*.25,50];nt([H]);return}O.current={active:!0,mode:Dt.shiftKey||Dt.button===1?"pan":"orbit",startX:Dt.clientX,startY:Dt.clientY,lastX:Dt.clientX,lastY:Dt.clientY,moved:!1}},yt=Dt=>{if(G.current){const at=j(Dt).point??[Dt.nativeEvent.offsetX*.25,Dt.nativeEvent.offsetY*.25,50];nt(Mt=>[...Mt,at]);return}const A=O.current;if(A.active){const tt=Dt.clientX-A.lastX,at=Dt.clientY-A.lastY;if(A.lastX=Dt.clientX,A.lastY=Dt.clientY,Math.hypot(Dt.clientX-A.startX,Dt.clientY-A.startY)>3&&(A.moved=!0),A.mode==="orbit"&&!v)F.current.theta-=tt*.008,F.current.phi=Math.max(.12,Math.min(Math.PI-.12,F.current.phi-at*.008));else{const Mt=F.current.radius*.002;F.current.target.x-=tt*Mt,F.current.target.y+=at*Mt}it();return}const H=j(Dt);H.faceId!==null?x(H.faceId):st!=null&&st.faces[0]&&x(st.faces[0].face_id)},Gt=Dt=>{var A;if(O.current.active){const H=!O.current.moved;if(O.current.active=!1,H&&st){const at=j(Dt).faceId??((A=st.faces[0])==null?void 0:A.face_id);at!=null&&z(at)}}if(G.current&&U.length>0&&st){G.current=!1;const H=j(Dt),tt=st.faces.find(Ct=>Ct.face_id===H.faceId)??st.faces[0]??{face_id:1,normal:[0,0,1],provenance_feature:st.feature_name},at=_.length+1,Mt=r2(tt.face_id,tt.normal,tt.provenance_feature);P({anchor_id:`@SpatialAnchor_${String(at).padStart(2,"0")}`,target_feature_name:tt.provenance_feature,picked_face_ids:[tt.face_id],picked_edge_ids:[],brush_stroke_world_pts:U,local_normal:tt.normal,inferred_semantic_selector:Mt,user_prompt_note:"3D Laser Brush Selection"}),nt([])}},ne=Dt=>{const A=Dt.deltaY>0?1.1:.91;F.current.radius=Math.max(40,Math.min(1200,F.current.radius*A)),it()};return _t.jsxs("div",{className:"relative h-full w-full overflow-hidden bg-slate-950 select-none",children:[_t.jsx("div",{ref:o,className:"h-full w-full cursor-crosshair",onPointerDown:St,onPointerMove:yt,onPointerUp:Gt,onWheel:ne,onPointerLeave:()=>{O.current.active=!1,x(null)}}),st&&_t.jsxs("div",{className:"pointer-events-none absolute top-3 left-3 rounded border border-cyan-500/40 bg-slate-900/80 px-3 py-1.5 font-mono text-xs text-cyan-300 backdrop-blur",children:[_t.jsxs("div",{children:["Step #",st.step_index+1,": ",st.feature_name," (",st.op_kind,")"]}),_t.jsxs("div",{className:"text-slate-300",children:["Z-Height:"," ",dd((st.bbox_max_mm[2]-st.bbox_min_mm[2])*s)," ","| Vol: ",UE(st.volume_after_mm3)]}),st.healing_warning&&_t.jsxs("div",{className:"mt-1 text-amber-400",children:["⚠ Self-Healed: ",dd(st.healing_warning.requested_value_mm)," →"," ",dd(st.healing_warning.fallback_value_mm)]})]}),_t.jsx("div",{className:"pointer-events-none absolute bottom-3 right-3 rounded bg-slate-900/70 px-2.5 py-1 font-mono text-[11px] text-slate-400",children:v?"2D Sketch View | Shift+Drag: Pan | Wheel: Zoom":"Drag: Orbit | Shift+Drag: Pan | Wheel: Zoom | Alt+Drag: Laser Brush | Click: Pick Face"}),M&&_t.jsx("div",{"data-testid":"mesh-loading",className:"pointer-events-none absolute bottom-3 left-3 rounded bg-slate-900/70 px-2.5 py-1 font-mono text-[11px] text-cyan-300",children:"Streaming binary mesh…"}),!M&&b&&_t.jsx("div",{"data-testid":"mesh-fallback-warning",className:"pointer-events-none absolute bottom-3 left-3 max-w-[60%] truncate rounded bg-slate-900/70 px-2.5 py-1 font-mono text-[11px] text-amber-400",title:b,children:"Binary mesh unavailable — rendering JSON fallback"})]})},l2=()=>{const{showGhostVolumes:o,showZebraStripes:e,sectionCutZ:i,backendStatus:s,backendUrl:l,mockMode:f,mockDataReady:h,lastError:d,sketchMode:p,toggleGhostVolumes:_,toggleZebraStripes:v,toggleSketchMode:g,syncWithBackend:S,connectBackend:M,ensureMockDataLoaded:b,setSectionCutZ:C,clearLastError:y,exportManufacturingFileAsync:x}=Ea();Ze.useEffect(()=>{f?b():M()},[f,b,M]);const z=async G=>{try{const{filename:O,content:F}=await x(G),D=new Blob([F],{type:"text/plain;charset=utf-8"}),w=URL.createObjectURL(D),B=document.createElement("a");B.href=w,B.download=O,B.click(),URL.revokeObjectURL(w)}catch{}},P=l.replace(/^https?:\/\//,""),U=f?"MOCK MODE — LOCAL DATA":s==="live"?`LIVE KERNEL ${P}`:s==="syncing"?"SYNCING...":"CONNECT BACKEND",nt=f?"bg-amber-600/80 text-white":s==="live"?"bg-emerald-600/80 text-white":s==="syncing"?"bg-amber-600/80 text-white":"bg-slate-800 text-slate-300 hover:bg-slate-700";return f&&!h?_t.jsx("div",{className:"flex h-screen w-screen items-center justify-center bg-slate-950 font-mono text-sm text-slate-300",children:_t.jsxs("div",{className:"flex flex-col items-center gap-2",children:[_t.jsx("span",{className:"text-base font-bold tracking-wider text-cyan-400",children:"AETHER-CAD L6"}),_t.jsx("span",{"data-testid":"mock-data-loading",children:"Loading offline mock workbench data…"})]})}):_t.jsxs("div",{className:"flex h-screen w-screen flex-col overflow-hidden bg-slate-950 text-slate-100",children:[_t.jsxs("header",{className:"flex items-center justify-between border-b border-slate-800 bg-slate-900 px-4 py-2",children:[_t.jsxs("div",{className:"flex items-center gap-3",children:[_t.jsx("span",{className:"font-mono text-sm font-bold tracking-wider text-cyan-400",children:"AETHER-CAD L6"}),_t.jsx(kE,{}),_t.jsx("span",{className:"rounded bg-slate-800 px-2 py-0.5 font-mono text-[11px] text-slate-300",children:"ISO 10303-21 AP242 Exact B-Rep Kernel"}),_t.jsx("button",{onClick:()=>void S(),className:`rounded px-2 py-0.5 font-mono text-[11px] font-semibold ${nt}`,children:U}),d&&_t.jsxs("button",{onClick:y,title:`${d} (click to dismiss)`,className:"max-w-[360px] truncate rounded bg-rose-950/80 px-2 py-0.5 font-mono text-[11px] text-rose-300",children:["⚠ ",d]})]}),_t.jsxs("div",{className:"flex items-center gap-2",children:[_t.jsx("button",{onClick:g,className:`rounded px-2.5 py-1 text-xs font-medium ${p?"bg-indigo-600 text-white":"bg-slate-800 text-slate-300"}`,children:"2D Sketch"}),_t.jsxs("button",{onClick:_,className:`flex items-center gap-1 rounded px-2.5 py-1 text-xs font-medium ${o?"bg-rose-600/80 text-white":"bg-slate-800 text-slate-300"}`,children:[_t.jsx(cE,{className:"h-3.5 w-3.5"}),"Ghost Booleans"]}),_t.jsxs("button",{onClick:v,className:`flex items-center gap-1 rounded px-2.5 py-1 text-xs font-medium ${e?"bg-cyan-600 text-white":"bg-slate-800 text-slate-300"}`,children:[_t.jsx(uE,{className:"h-3.5 w-3.5"}),"Class-A Zebra"]}),_t.jsxs("div",{className:"flex items-center gap-1.5 rounded bg-slate-800 px-2 py-1 text-xs",children:[_t.jsx("span",{className:"text-slate-400",children:"Cut Z"}),_t.jsx("input",{type:"range",min:5,max:60,value:i,onChange:G=>C(parseFloat(G.target.value)),className:"w-20 accent-cyan-400"})]}),_t.jsxs("button",{onClick:()=>void z("stp"),className:"flex items-center gap-1 rounded bg-emerald-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-emerald-500",children:[_t.jsx(lE,{className:"h-3.5 w-3.5"}),"Export .STP (AP242)"]}),_t.jsx("button",{onClick:()=>void z("igs"),className:"rounded bg-slate-800 px-2.5 py-1 text-xs font-medium text-slate-200 hover:bg-slate-700",children:".IGS"}),_t.jsx("button",{onClick:()=>void z("dxf"),className:"rounded bg-slate-800 px-2.5 py-1 text-xs font-medium text-slate-200 hover:bg-slate-700",children:".DXF"}),_t.jsx("button",{onClick:()=>void z("hlr_svg"),className:"rounded bg-slate-800 px-2.5 py-1 text-xs font-medium text-slate-200 hover:bg-slate-700",children:".SVG"})]})]}),_t.jsxs("div",{className:"grid flex-1 grid-cols-12 overflow-hidden",children:[_t.jsx("div",{className:"col-span-3 h-full overflow-hidden",children:_t.jsx(FE,{})}),_t.jsx("div",{className:"col-span-6 h-full overflow-hidden",children:_t.jsx(o2,{})}),_t.jsxs("div",{className:"col-span-3 flex h-full flex-col overflow-y-auto border-l border-slate-800 bg-slate-950",children:[_t.jsx(HE,{}),_t.jsx(VE,{}),_t.jsx(XE,{})]})]}),_t.jsx(GE,{})]})};aE.createRoot(document.getElementById("root")).render(_t.jsx(gu.StrictMode,{children:_t.jsx(l2,{})}));
