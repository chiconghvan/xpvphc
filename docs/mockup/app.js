'use strict';

const icons = {
  book:'<rect x="4" y="3" width="16" height="18" rx="2"/><path d="M8 3v18m4-13h4m-4 4h4m-4 4h4"/>',
  grid:'<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>',
  users:'<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2m20 0v-2a4 4 0 0 0-3-4m-3-12a4 4 0 0 1 0 8"/><circle cx="9" cy="7" r="4"/>',
  folder:'<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M3 11h18"/>',
  clock:'<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  file:'<path d="M6 2h8l4 4v16H6zM14 2v5h4M9 12h6m-6 4h6"/>',
  chart:'<path d="M4 4v16h16M8 16v-4m4 4V8m4 8V5"/>',
  import:'<path d="M12 3v12m-4-4 4 4 4-4M4 15v5h16v-5"/>',
  gear:'<circle cx="12" cy="12" r="3"/><path d="M12 2v3m0 14v3M2 12h3m14 0h3M5 5l2 2m10 10 2 2M5 19l2-2M17 7l2-2"/><circle cx="12" cy="12" r="7"/>',
  search:'<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4 4"/>',
  plus:'<path d="M12 5v14M5 12h14"/>',
  arrow:'<path d="M4 12h16m-6-6 6 6-6 6"/>',
  back:'<path d="M20 12H4m6-6-6 6 6 6"/>',
  alert:'<path d="M12 3 2.6 20h18.8L12 3zm0 6v4m0 3v.1"/>',
  check:'<path d="m5 12 4 4L19 6"/>',
  close:'<path d="m6 6 12 12M6 18 18 6"/>',
  filter:'<path d="M3 5h18l-7 8v5l-4 2v-7z"/>',
  moon:'<path d="M20 15.4A8.6 8.6 0 0 1 8.6 4a9 9 0 1 0 11.4 11.4Z"/>',
  shield:'<path d="M12 22c5-3 8-6 8-13V5l-8-3-8 3v4c0 7 3 10 8 13z"/><path d="m9 12 2 2 4-4"/>',
  send:'<path d="M22 2 9 15m13-13-7 20-6-7-7-6Z"/>'
};
const icon = name => `<svg aria-hidden="true" viewBox="0 0 24 24">${icons[name] || icons.file}</svg>`;
const escapeHtml = value => String(value ?? '').replace(/[&<>"']/g, char => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[char]));
const displayDate = date => /^\d{4}-\d{2}-\d{2}$/.test(date||'') ? date.split('-').reverse().join('/') : (date || '—');
const currency = number => `${new Intl.NumberFormat('vi-VN').format(number)} ₫`;
const workspace = document.querySelector('#workspace');
const navigation = document.querySelector('#navigation');
const overlay = document.querySelector('#overlay');
const notice = document.querySelector('#notice');
const globalInput = document.querySelector('#global');

const navItems = [
  ['work','book','Sổ vụ việc'],['subjects','users','Đối tượng'],['measures','shield','Biện pháp áp dụng'],
  ['reports','chart','Báo cáo'],['import','import','Nhập dữ liệu'],['settings','gear','Danh mục & quản trị']
];
const subjects = [
  {id:'ĐT-0148',name:'Trần An Bình',kind:'Cá nhân',identity:'•••• •••• 0184',address:'Phường Minh An'},
  {id:'ĐT-0137',name:'Công ty TNHH Sao Sáng',kind:'Tổ chức',identity:'MSDN •••• 0208',address:'Phường Tân Lâm'},
  {id:'ĐT-0153',name:'Lê Hoài Nam',kind:'Cá nhân',identity:'•••• •••• 2630',address:'Phường Minh An'},
  {id:'ĐT-0156',name:'Phạm Thảo Vy',kind:'Cá nhân',identity:'•••• •••• 0041',address:'Phường Đông Hải'},
  {id:'ĐT-0162',name:'Công ty TNHH Bắc Nguyên',kind:'Tổ chức',identity:'MSDN •••• 0467',address:'Phường Đông Hải'},
  {id:'ĐT-0098',name:'Nguyễn Gia Phúc',kind:'Cá nhân',identity:'•••• •••• 3310',address:'Phường Tân Lâm'}
];
const fined='Xử phạt';
const outcomes=[fined,'Không ra quyết định xử phạt','Áp dụng nhắc nhở','Chuyển truy cứu trách nhiệm hình sự'];
const forms=['Phạt tiền','Cảnh cáo','Đình chỉ hoạt động có thời hạn','Tịch thu tang vật, phương tiện','Trục xuất','Tước quyền sử dụng giấy phép, chứng chỉ hành nghề có thời hạn'];
const extraForms=['',...forms.slice(2)];
const unit='Đơn vị nghiệp vụ 01';
const caseDate='2026-12-08';
function sampleCase(id,subject,behavior,sector,occurredOn,decisionNo,issued,form,fine,extra={}) {
  return {id:'VV-2026-'+id,subject,behavior,sector,occurredOn,unit,source:'Kiểm tra trực tiếp',
    location:subjects[subject].address,decisionNo,issued,form,fine,outcome:fined,issuer:unit,
    signer:'Nguyễn Minh Sơn',signerTitle:'Người có thẩm quyền',basis:'Theo bản quyết định lưu hồ sơ',
    minutes:decisionNo?{no:'BB-2026-'+id,on:extra.occurredThroughOn||occurredOn,maker:'An Hòa',place:'Trụ sở đơn vị',location:subjects[subject].address}:null,
    ...extra};
}
const cases = [
  sampleCase('0184',0,'Gây mất trật tự tại nơi công cộng','An ninh, trật tự','2026-11-20','129/QĐ-XPVPHC','2026-11-24',forms[0],2500000),
  sampleCase('0178',1,'Vi phạm quy định về vệ sinh môi trường','Môi trường','2026-11-18','125/QĐ-XPVPHC','2026-11-23',forms[0],7500000,{occurredThroughOn:'2026-11-21',remedy:'Khôi phục tình trạng ban đầu'}),
  sampleCase('0189',2,'Vi phạm quy định về trật tự đô thị','Trật tự đô thị','2026-11-25','133/QĐ-XPVPHC','2026-11-27',forms[0],1800000,{remedy:'Buộc tháo dỡ phần công trình vi phạm'}),
  sampleCase('0191',3,'','An ninh, trật tự','2026-11-22','','','',0,{outcome:outcomes[1],reason:'Kết luận ghi trong hồ sơ lưu.'}),
  sampleCase('0193',4,'Vi phạm quy định về quản lý chất thải','Môi trường','2026-11-24','130/QĐ-XPVPHC','2026-11-25',forms[1],0,{preventive:'Tạm giữ tang vật, phương tiện',preventiveReason:'Xác minh tình tiết vụ việc theo hồ sơ lưu.'}),
  sampleCase('0167',5,'Vi phạm quy định nơi công cộng','An ninh, trật tự','2026-11-19','118/QĐ-XPVPHC','2026-11-21',forms[0],1500000),
  sampleCase('0116',0,'Vi phạm trật tự đô thị','Trật tự đô thị','2026-10-12','087/QĐ-XPVPHC','2026-10-15',forms[0],1000000)
];
const reportNames={'01':'Tổng hợp xử phạt','02':'Hình thức xử phạt và cưỡng chế','03':'Khắc phục hậu quả và ngăn chặn','04':'Biện pháp xử lý hành chính'};
const caseFields=party=>({party,occurredOn:'',occurredThroughOn:'',isRange:false,source:'Kiểm tra trực tiếp',outcome:fined,hasMinutes:false,unit,issuer:unit,form:forms[0]});
const state={route:'work',focus:0,subject:0,query:'',filter:'',tab:'Tổng quan',report:'01',reportFrom:'2026-01-01',reportTo:caseDate,step:1,wizard:caseFields('0'),formKind:'Cá nhân',formDraft:{},authorized:false};
const sanctionsByDecision=c=>[
  ['Xử phạt bổ sung',c.extra],['Khắc phục hậu quả',c.remedy],['Ngăn chặn',c.preventive]
].filter(([,name])=>Boolean(name));
function measureRows() {
  const query=state.query.trim().toLocaleLowerCase('vi');
  return cases.flatMap((c,index)=>c.decisionNo?sanctionsByDecision(c).map(([group,name])=>({c,index,group,name})):[])
    .filter(({c,group,name})=>(!state.filter||group===state.filter)&&[subjects[c.subject].name,c.decisionNo,name].join(' ').toLocaleLowerCase('vi').includes(query));
}
function violationPeriod(c) {
  const from=displayDate(c.occurredOn);
  return c.occurredThroughOn?from+' – '+displayDate(c.occurredThroughOn):from;
}
function reportRows() {
  const within=date=>Boolean(date)&&date>=state.reportFrom&&date<=state.reportTo;
  const recorded=cases.filter(c=>within(c.occurredOn));
  const decisions=cases.filter(c=>c.outcome===fined&&within(c.issued));
  const count=(label,source)=>[label,source.length,'count',source];
  return {
    '01':[
      count('Vụ đã ghi sổ theo ngày bắt đầu vi phạm',recorded),count('Quyết định xử phạt đã ban hành',decisions),
      count('Vụ không ra quyết định xử phạt',recorded.filter(c=>c.outcome===outcomes[1])),
      ['Tiền phạt theo quyết định',decisions.reduce((sum,c)=>sum+c.fine,0),'money',decisions]
    ],
    '02':forms.map(form=>count(form,decisions.filter(c=>c.form===form||c.extra===form))),
    '03':[
      count('QĐ áp dụng khắc phục hậu quả',decisions.filter(c=>c.remedy)),
      count('QĐ ghi nhận biện pháp ngăn chặn',decisions.filter(c=>c.preventive))
    ],
    '04':[]
  }[state.report];
}
let toastTimer;
let nextField = 0;
let returnFocus;
let actionTrigger;

const current = () => cases[state.focus];
function btn(label, action, {variant='', symbol='', key=''}={}) {
  const className = variant === 'primary' ? 'btn primary' : (variant || 'btn');
  return `<button type="button" class="${className}" data-action="${action}" ${key !== '' ? 'data-key="'+escapeHtml(key)+'"' : ''}>${symbol ? icon(symbol) : ''}${label}</button>`;
}
function heading(title, desc, actions='', previous='') {
  return `${previous}<div class="head"><div><h1>${title}</h1>${desc ? '<p class="sub">'+desc+'</p>' : ''}</div><div class="head-actions">${actions}</div></div>`;
}
function back(label, route) {
  return `<div class="bread">${btn(label,'nav',{key:route,variant:'plain',symbol:'back'})}</div>`;
}
function paneHead(name, right='', subtitle='') {
  return `<div class="pane-head"><div><h2>${name}</h2>${subtitle ? '<p class="caption">'+subtitle+'</p>' : ''}</div>${right}</div>`;
}
function facts(pairs) {
  return `<dl class="facts">${pairs.map(([label,value])=>`<dt>${label}</dt><dd>${value}</dd>`).join('')}</dl>`;
}
const numericColumns=new Set(['Mức phạt','Tiền phạt','Số tiền','Số vụ']);
function table(headers, rows, foot='') {
  return `<div class="table-box"><table><thead><tr>${headers.map(h=>'<th scope="col"'+(numericColumns.has(h)?' class="num"':'')+'>'+h+'</th>').join('')}</tr></thead><tbody>${rows.join('')}</tbody></table></div>${foot}`;
}
function empty(title, message, action='') {
  return `<div class="empty"><strong>${title}</strong><p>${message}</p>${action}</div>`;
}
function field(label, name, options={}) {
  const {value='', required=false, type='text', values, wide=false, placeholder=''} = options;
  const id = `field-${++nextField}`;
  const opts = values ? values.map(option => {
    const [key,title] = Array.isArray(option) ? option : [option,option];
    return `<option value="${escapeHtml(key)}" ${String(key) === String(value) ? 'selected' : ''}>${escapeHtml(title)}</option>`;
  }).join('') : '';
  const shared = `id="${id}" name="${name}" ${required ? 'required' : ''} data-label="${escapeHtml(label)}"`;
  const input = values ? `<select ${shared}>${opts}</select>` : type === 'textarea'
    ? `<textarea ${shared} placeholder="${escapeHtml(placeholder)}">${escapeHtml(value)}</textarea>`
    : `<input ${shared} type="${type}" ${type === 'number' ? 'min="1" step="1"' : ''} value="${escapeHtml(value)}" placeholder="${escapeHtml(placeholder)}">`;
  return `<label class="field ${wide ? 'wide' : ''}" for="${id}"><span>${label}${required ? ' <strong>*</strong>' : ''}</span>${input}</label>`;
}

function toast(message) {
  clearTimeout(toastTimer);
  notice.textContent=message;
  notice.classList.add('show');
  toastTimer=setTimeout(()=>notice.classList.remove('show'),2800);
}
function draftFrom(form) {
  return Object.fromEntries([...new FormData(form)].map(([key,value])=>[key,typeof value==='string'?value.trim():value]));
}
function validate(form) {
  form.querySelector('.validation')?.remove();
  form.querySelectorAll('.error').forEach(node=>node.remove());
  form.querySelectorAll('[aria-invalid]').forEach(node=>node.removeAttribute('aria-invalid'));
  const errors = [...form.querySelectorAll('input,select,textarea')].filter(input=>!input.validity.valid || (input.required&&typeof input.value==='string'&&!input.value.trim()));
  if (!errors.length) return true;
  const summary=document.createElement('div');
  summary.className='validation';
  summary.tabIndex=-1;
  summary.innerHTML=`<strong>Kiểm tra ${errors.length} trường</strong><ul>${errors.map(input=>`<li><a href="#${input.id}" data-action="focus" data-key="${input.id}">${escapeHtml(input.dataset.label)}</a></li>`).join('')}</ul>`;
  errors.forEach(input=>{
    input.setAttribute('aria-invalid','true');
    const note=document.createElement('span');
    note.className='error';
    note.textContent=(input.validity.valueMissing||!input.value.trim())?'Vui lòng nhập hoặc chọn giá trị.':(input.validationMessage||'Giá trị chưa đúng định dạng.');
    input.after(note);
  });
  form.prepend(summary);
  summary.focus();
  return false;
}

function ledgerStats() {
  const entries=[['Vụ việc đã ghi sổ',cases.length,'folder'],['Đối tượng trong sổ',new Set(cases.map(c=>c.subject)).size,'users'],['Quyết định xử phạt',cases.filter(c=>c.outcome===fined).length,'file'],['Tiền phạt theo quyết định',currency(cases.reduce((sum,c)=>sum+c.fine,0)),'chart']];
  return `<div class="stats">${entries.map(([name,value,glyph])=>`<div class="stat"><span class="stat-icon">${icon(glyph)}</span><span><span class="stat-name">${name}</span><span class="counter">${value}</span></span></div>`).join('')}</div>`;
}
function caseRows() {
  const query=state.query.trim().toLocaleLowerCase('vi');
  return cases.map((c,index)=>({c,index})).filter(({c})=>{
    const searchable=[c.id,c.behavior,c.decisionNo,c.minutes?.no,subjects[c.subject]?.name].join(' ').toLocaleLowerCase('vi');
    return (!state.filter||c.sector===state.filter)&&searchable.includes(query);
  }).sort((a,b)=>b.c.occurredOn.localeCompare(a.c.occurredOn)||b.c.id.localeCompare(a.c.id));
}
function caseTable() {
  const records=caseRows();
  const rows=records.map(({c,index})=>`<tr ${state.focus===index?'data-chosen':''}>
    <td>${btn(c.id,'select-case',{key:index,variant:'plain'})}<small>${escapeHtml(c.sector||'—')}</small></td>
    <td><strong>${escapeHtml(subjects[c.subject]?.name)}</strong><small>${escapeHtml(c.decisionNo||c.outcome)}</small></td>
    <td><span class="mono">${violationPeriod(c)}</span></td>
    <td class="num">${c.fine?currency(c.fine):'—'}</td></tr>`);
  return table(['Mã vụ / Lĩnh vực','Đối tượng / Văn bản','Thời gian vi phạm','Tiền phạt'],rows.length?rows:[
    `<tr><td colspan="4">${empty('Không tìm thấy vụ việc','Thử đổi từ khóa hoặc lĩnh vực.',btn('Xóa bộ lọc','reset-filter',{variant:'plain'}))}</td></tr>`
  ],`<div class="pane-foot"><span class="count">${records.length} vụ việc</span><span class="caption">Ngày bắt đầu vi phạm mới nhất trước</span></div>`);
}
function caseFilters() {
  const sectors=[...new Set(cases.map(c=>c.sector).filter(Boolean))].sort((a,b)=>a.localeCompare(b,'vi'));
  return `<div class="toolbar"><input id="case-query" type="search" aria-label="Tìm vụ việc" placeholder="Mã vụ, số BB/QĐ, đối tượng" value="${escapeHtml(state.query)}"><label><span class="caption">Lĩnh vực</span><select id="case-filter"><option value="">Tất cả</option>${sectors.map(label=>`<option ${label===state.filter?'selected':''}>${escapeHtml(label)}</option>`).join('')}</select></label></div>`;
}
function inspector() {
  const matching=caseRows();
  if (!matching.length) return `<aside class="pane">${paneHead('Chi tiết vụ việc')}${empty('Chưa có vụ việc để xem','Các hồ sơ phù hợp sẽ xuất hiện trong danh sách.')}</aside>`;
  if (!matching.some(row=>row.index===state.focus)) state.focus=matching[0].index;
  const c=current(), person=subjects[c.subject];
  return `<aside class="pane" aria-label="Chi tiết vụ đang chọn">
    ${paneHead('Chi tiết vụ việc')}
    <div class="inset"><div class="case-id">${c.id}</div><div class="case-title">${escapeHtml(c.behavior||c.outcome)}</div><div class="muted">${escapeHtml(person.name)}</div></div>
    <div class="section">${facts([['Kết quả xử lý',escapeHtml(c.outcome)],['Thời gian vi phạm',violationPeriod(c)],['Biên bản',escapeHtml(c.minutes?.no||'—')],['Quyết định',escapeHtml(c.decisionNo||'—')],['Tiền phạt',currency(c.fine)]])}</div>
    <div class="pane-foot">${btn('Mở hồ sơ','open-case',{variant:'primary',key:state.focus})}</div>
  </aside>`;
}
function workPage() {
  const selected=inspector();
  return `${heading('Sổ vụ việc','Tra cứu và thống kê các vụ đã xử lý xong.',btn('Ghi sổ vụ việc','new-case',{variant:'primary',symbol:'plus'}))}
    ${ledgerStats()}<div class="split"><section class="pane">${paneHead('Danh sách vụ việc')}${caseFilters()}${caseTable()}</section>${selected}</div>`;
}
function subjectsPage() {
  const rows=subjects.map((person,index)=>({person,index})).filter(({person})=>[person.name,person.id].join(' ').toLocaleLowerCase('vi').includes(state.query.toLocaleLowerCase('vi')) && (!state.filter||person.kind===state.filter));
  return `${heading('Đối tượng','Hồ sơ cá nhân, tổ chức và các vụ liên quan.',btn('Thêm đối tượng','new-subject',{variant:'primary',symbol:'plus'}))}
    <div class="pane"><div class="toolbar"><input id="subject-query" type="search" aria-label="Tìm đối tượng" placeholder="Tìm họ tên, tên tổ chức hoặc mã" value="${escapeHtml(state.query)}"><label><span class="caption">Loại</span><select id="subject-filter"><option value="">Tất cả</option><option ${state.filter==='Cá nhân'?'selected':''}>Cá nhân</option><option ${state.filter==='Tổ chức'?'selected':''}>Tổ chức</option></select></label></div>
    ${table(['Đối tượng','Loại','CCCD / Mã số DN','Địa bàn','Số vụ'],rows.length?rows.map(({person,index})=>`<tr><td>${btn(escapeHtml(person.name),'open-subject',{key:index,variant:'plain'})}<small>${person.id}</small></td><td>${person.kind}</td><td>${person.identity}</td><td>${escapeHtml(person.address)}</td><td class="num">${cases.filter(c=>c.subject===index).length}</td></tr>`):[`<tr><td colspan="5">${empty('Không tìm thấy đối tượng','Thử điều chỉnh điều kiện tìm kiếm.')}</td></tr>`],`<div class="pane-foot"><span class="count">${rows.length} đối tượng</span></div>`)}</div>`;
}
function subjectDetail() {
  const person=subjects[state.subject];
  if (!person) return subjectsPage();
  return `${heading(escapeHtml(person.name),person.id+' · '+person.kind,btn('Ghi sổ vụ việc','new-case',{key:state.subject,variant:'primary',symbol:'plus'}),back('Đối tượng','subjects'))}
    <div class="split"><section class="pane">${paneHead('Vụ việc liên quan')}${table(['Mã vụ','Hành vi hoặc kết quả','Thời gian vi phạm'],cases.map((c,index)=>({c,index})).filter(({c})=>c.subject===state.subject).map(({c,index})=>`<tr><td>${btn(c.id,'open-case',{key:index,variant:'plain'})}</td><td>${escapeHtml(c.behavior||c.outcome)}</td><td>${violationPeriod(c)}</td></tr>`))}</section>
    <aside class="pane">${paneHead('Thông tin đối tượng')}<div class="inset">${facts([['Loại',person.kind],['CCCD / Mã số DN',person.identity],['Địa chỉ',escapeHtml(person.address)]])}</div></aside></div>`;
}
function personFields(prefix,required,representative=false) {
  const fieldValue=(label,name,opts={})=>field(label,prefix+name,{value:state.formDraft[prefix+name]||'',...opts});
  return [
    fieldValue('Họ và tên','name',{required}),fieldValue('Ngày sinh','birth',{type:'date',required}),
    fieldValue('Giới tính','gender',{required,values:[['','Chọn giới tính'],'Nam','Nữ','Thông tin khác theo hồ sơ']}),
    fieldValue('Số CCCD','idno',{required,placeholder:'12 chữ số'}),
    fieldValue('Địa chỉ thường trú','permanent',{wide:true,required}),fieldValue('Địa chỉ cư trú','current',{wide:true,required:required&&representative}),
    fieldValue('Ngày cấp CCCD','issue',{type:'date'}),fieldValue('Nơi cấp CCCD','issuer'),
    fieldValue('Số điện thoại','phone',{type:'tel'}),...(representative?[fieldValue('Chức vụ','title')]:[])
  ].join('');
}
function subjectForm() {
  const org=state.formKind==='Tổ chức';
  const orgFields=[['Tên tổ chức','orgName',true,true],['Mã số doanh nghiệp','enterprise'],['Mã định danh tổ chức','identifier'],['Địa chỉ trụ sở','hq',false,true],['Số GCN đăng ký kinh doanh','cert'],['Nơi cấp GCN','certIssuer'],['Ngày cấp GCN','certOn',false,false,'date']].map(([label,name,required=false,wide=false,type='text'])=>field(label,name,{value:state.formDraft[name]||'',required,wide,type})).join('');
  return `${heading('Thêm đối tượng','', '',back('Đối tượng','subjects'))}
  <form id="subject-form" class="pane form-layout" novalidate>
    <div class="inset"><div class="buttonbar" role="group" aria-label="Loại đối tượng">${btn('Cá nhân','subject-kind',{key:'Cá nhân',variant:org?'':'primary'})}${btn('Tổ chức','subject-kind',{key:'Tổ chức',variant:org?'primary':''})}</div></div>
    ${org?`<section class="section"><h2 class="form-title">Tổ chức</h2><div class="fields">${orgFields}</div></section>
      <section class="section"><h2 class="form-title">Đại diện theo pháp luật</h2><div class="fields">${personFields('rep_',true,true)}</div></section>
      <section class="section"><div class="flex-between"><h2>Người được ủy quyền</h2>${btn(state.authorized?'Thu gọn':'Thêm người được ủy quyền','toggle-authorized',{symbol:state.authorized?'':'plus'})}</div>${state.authorized?`<div class="space"></div><div class="fields">${personFields('auth_',false)}${field('Số văn bản ủy quyền','auth_ref',{value:state.formDraft.auth_ref})}${field('Phạm vi ủy quyền','auth_scope',{wide:true,value:state.formDraft.auth_scope})}</div>`:''}</section>`:
      `<section class="section"><h2 class="form-title">Thông tin cá nhân</h2><div class="fields">${personFields('person_',true)}</div></section>`}
    <div class="form-foot"><span class="caption">* Trường bắt buộc</span><div class="buttonbar">${btn('Xác nhận đối tượng','save-subject',{variant:'primary'})}</div></div>
  </form>`;
}
function wizard() {
  const w=state.wizard;
  const steps=['Đối tượng','Hồ sơ xử phạt','Xác nhận thông tin'];
  const valueField=(label,name,options={})=>field(label,name,{value:w[name]??'',...options});
  const reqDate=(label,name)=>valueField(label,name,{type:'date',required:true});
  const hasDecision=w.outcome===fined;
  let inner;
  if (state.step===1) {
    inner=`<h2>Chọn đối tượng vi phạm</h2><div class="choice-list">${subjects.map((s,i)=>`<label class="choice"><input type="radio" name="party" value="${i}" ${String(i)===w.party?'checked':''}><span><strong>${escapeHtml(s.name)}</strong><small>${s.id} · ${s.kind} · ${s.identity}</small></span></label>`).join('')}</div>`;
  } else if (state.step===2) {
    inner=`<div class="stack"><section>
      <h2 class="form-title">Biên bản vi phạm hành chính</h2>
      <label class="toggle"><input type="checkbox" id="has-minutes" ${w.hasMinutes?'checked':''}> Có biên bản</label>
      ${w.hasMinutes?`<div class="space"></div><div class="fields">
        ${valueField('Số biên bản','minutesNo',{required:true})}${reqDate('Ngày lập','minutesOn')}
        ${valueField('Người lập','minutesMaker',{required:true})}${valueField('Địa điểm lập','minutesPlace',{required:true})}
        ${valueField('Địa điểm vi phạm ghi trên BB','minutesLocation',{required:true,wide:true})}
      </div>`:''}
    </section><section>
      <h2 class="form-title">Quyết định xử phạt</h2>
      <div class="fields">
        ${valueField('Kết quả xử lý','outcome',{required:true,values:outcomes})}
        ${valueField('Lĩnh vực','sector',{values:['','An ninh, trật tự','Môi trường','Trật tự đô thị','Khác']})}
        <fieldset class="field wide date-period">
          <legend>Thời gian vi phạm <strong>*</strong></legend>
          <label class="toggle"><input type="checkbox" id="has-range" ${w.isRange?'checked':''}> Nhập khoảng thời gian</label>
          <div class="fields">${reqDate(w.isRange?'Từ ngày':'Ngày vi phạm','occurredOn')}${w.isRange?reqDate('Đến ngày','occurredThroughOn'):''}</div>
        </fieldset>
        ${valueField('Địa điểm vi phạm','location',{required:true,wide:true})}
        ${valueField('Nguồn phát hiện','source',{values:['Kiểm tra trực tiếp','Cơ quan tố tụng chuyển đến','Tiếp nhận phản ánh','Thiết bị kỹ thuật']})}
        ${valueField('Cơ quan lưu hồ sơ','unit',{required:true})}
        ${hasDecision?[
          valueField('Số quyết định','decisionNo',{required:true}),reqDate('Ngày ban hành','issued'),
          valueField('Cơ quan ban hành','issuer',{wide:true,required:true}),
          valueField('Người ký','signer',{required:true}),valueField('Chức vụ / chức danh','signerTitle',{required:true}),
          valueField('Hành vi vi phạm','behavior',{type:'textarea',wide:true,required:true}),
          valueField('Văn bản · Điều, khoản, điểm','basis',{wide:true,required:true}),
          valueField('Hình thức chính','form',{values:forms,required:true}),
          ...(w.form===forms[0]?[valueField('Mức phạt (đồng)','fine',{type:'number',required:true})]:[]),
          valueField('Hình thức bổ sung','extra',{values:extraForms}),
          valueField('Biện pháp khắc phục','remedy'),valueField('Biện pháp ngăn chặn','preventive'),
          valueField('Lý do áp dụng ngăn chặn','preventiveReason'),
          valueField('Tình tiết tăng nặng hoặc giảm nhẹ','circumstances',{type:'textarea',wide:true})
        ].join(''):[
          valueField('Số văn bản liên quan','resultNo'),
          valueField('Căn cứ và nội dung kết quả','reason',{required:true,type:'textarea',wide:true})
        ].join('')}
        ${valueField('Ghi chú','notes',{type:'textarea',wide:true})}
      </div>
    </section></div>`;
  } else {
    inner=`<h2 class="form-title">Thông tin hồ sơ</h2>${facts([
      ['Đối tượng',escapeHtml(subjects[Number(w.party)]?.name)],
      ['Thời gian vi phạm',violationPeriod({occurredOn:w.occurredOn,occurredThroughOn:w.isRange?w.occurredThroughOn:''})],
      ['Địa điểm vi phạm',escapeHtml(w.location)],['Lĩnh vực',escapeHtml(w.sector||'—')],
      ['Nguồn phát hiện',escapeHtml(w.source)],['Cơ quan lưu hồ sơ',escapeHtml(w.unit)],
      ['Biên bản',escapeHtml(w.hasMinutes?w.minutesNo:'—')],['Kết quả xử lý',escapeHtml(w.outcome)],
      ...(hasDecision?[
        ['Quyết định',escapeHtml(w.decisionNo)],['Ngày ban hành',displayDate(w.issued)],['Cơ quan ban hành',escapeHtml(w.issuer)],
        ['Người ký',escapeHtml(w.signer)+' · '+escapeHtml(w.signerTitle)],['Hành vi vi phạm',escapeHtml(w.behavior)],
        ['Căn cứ',escapeHtml(w.basis)],['Hình thức xử phạt',escapeHtml(w.form)],['Tiền phạt',currency(w.form===forms[0]?Number(w.fine):0)],
        ...(w.extra?[['Hình thức bổ sung',escapeHtml(w.extra)]]:[]),
        ...(w.remedy?[['Khắc phục hậu quả',escapeHtml(w.remedy)]]:[]),
        ...(w.preventive?[['Ngăn chặn',escapeHtml(w.preventive)]]:[])
      ]:[['Số văn bản',escapeHtml(w.resultNo||'—')],['Căn cứ, nội dung',escapeHtml(w.reason)]])
    ])}`;
  }
  const finalStep=state.step===steps.length;
  return `${heading(finalStep?'Xác nhận thông tin':'Ghi sổ vụ việc','', '',back('Sổ vụ việc','work'))}<form id="wizard" class="pane form-layout ledger-form" novalidate>
    <ol class="steps">${steps.map((label,i)=>`<li ${i+1===state.step?'aria-current="step"':''}><span class="step-no">${i+1}</span>${label}</li>`).join('')}</ol>
    <div class="inset">${inner}</div>
    <div class="form-foot"><div class="buttonbar">${state.step>1?btn('Quay lại','wizard-back',{symbol:'back'}):btn('Hủy','nav',{key:'work',variant:'ghost'})}</div>
    <div class="buttonbar">${btn(finalStep?'Xác nhận và ghi sổ':'Tiếp tục','wizard-next',{variant:'primary',symbol:finalStep?'check':'arrow'})}</div></div>
  </form>`;
}
const detailTabs=['Tổng quan','Biên bản','Quyết định','Tài liệu'];
function detailPage() {
  const c=current(),person=subjects[c.subject];
  let contents='';
  if (state.tab==='Tổng quan') {
    contents=`<div class="split inset"><section><h2 class="form-title">Thông tin vụ việc</h2>${facts([
      ['Hành vi hoặc kết quả',escapeHtml(c.behavior||c.outcome)],['Đối tượng',btn(escapeHtml(person.name),'open-subject',{key:c.subject,variant:'plain'})],
      ['Thời gian vi phạm',violationPeriod(c)],['Địa điểm vi phạm',escapeHtml(c.location)],
      ['Lĩnh vực',escapeHtml(c.sector||'—')],['Nguồn',escapeHtml(c.source)],['Đơn vị lưu hồ sơ',escapeHtml(c.unit)]
    ])}</section><section><h2 class="form-title">Kết quả ghi sổ</h2>${facts([
      ['Kết quả',escapeHtml(c.outcome)],['Số quyết định',escapeHtml(c.decisionNo||'—')],['Số tiền phạt',currency(c.fine)],
      ...(c.notes?[['Ghi chú',escapeHtml(c.notes)]]:[])
    ])}</section></div>`;
  } else if (state.tab==='Biên bản') {
    contents=`<div class="inset"><h2 class="form-title">Biên bản vi phạm hành chính</h2>
      ${c.minutes?facts([['Số biên bản',escapeHtml(c.minutes.no)],['Người lập',escapeHtml(c.minutes.maker)],['Ngày lập',displayDate(c.minutes.on)],['Địa điểm lập',escapeHtml(c.minutes.place)],['Địa điểm vi phạm',escapeHtml(c.minutes.location)]])
        :empty('Hồ sơ không có biên bản','Kiểm tra căn cứ và tài liệu lưu tại hồ sơ.')}</div>`;
  } else if (state.tab==='Quyết định') {
    contents=`<div class="inset"><h2 class="form-title">Quyết định xử phạt</h2>
      ${c.decisionNo?`<div class="summary"><div><small>Số quyết định</small><strong>${escapeHtml(c.decisionNo)}</strong></div><div><small>Ngày ban hành</small><strong>${displayDate(c.issued)}</strong></div><div><small>Cơ quan</small><strong>${escapeHtml(c.issuer)}</strong></div><div><small>Người ký</small><strong>${escapeHtml(c.signer)}</strong><small>${escapeHtml(c.signerTitle)}</small></div></div>
      ${table(['Đối tượng / Hành vi','Căn cứ','Hình thức chính','Mức phạt'],[`<tr><td><strong>${escapeHtml(person.name)}</strong><small>${escapeHtml(c.behavior)}</small></td><td>${escapeHtml(c.basis)}</td><td>${escapeHtml(c.form)}</td><td class="num">${currency(c.fine)}</td></tr>`])}
      <div class="section">${facts([['Xử phạt bổ sung',escapeHtml(c.extra||'—')],['Khắc phục hậu quả',escapeHtml(c.remedy||'—')],['Ngăn chặn',escapeHtml(c.preventive||'—')],['Lý do ngăn chặn',escapeHtml(c.preventiveReason||'—')],['Tăng nặng / giảm nhẹ',escapeHtml(c.circumstances||'—')]])}</div>`:
      facts([['Kết quả xử lý',escapeHtml(c.outcome)],['Số văn bản liên quan',escapeHtml(c.resultNo||'—')],['Căn cứ, nội dung',escapeHtml(c.reason||'—')]])}</div>`;

  } else {
    contents=`<div class="inset"><div class="flex-between"><h2>Tài liệu hồ sơ</h2>${btn('Thêm tài liệu','add-file',{variant:'primary',symbol:'plus'})}</div>
      <ul class="document-list">${(c.files||[]).map(name=>`<li><span>${escapeHtml(name)}</span></li>`).join('')}${c.minutes?'<li><span>Biên bản vi phạm.pdf<small>Bút lục 01</small></span><span>PDF</span></li>':''}${c.decisionNo?'<li><span>Quyết định xử phạt.pdf<small>Bút lục 02</small></span><span>PDF</span></li>':''}</ul></div>`;
  }
  return `${heading(c.id,escapeHtml(c.behavior||c.outcome),'',back('Sổ vụ việc','work'))}
    <section class="pane"><div class="summary"><div><small>Đối tượng</small><strong>${escapeHtml(person.name)}</strong></div><div><small>Kết quả xử lý</small><strong>${escapeHtml(c.outcome)}</strong></div><div><small>Thời gian vi phạm</small><strong>${violationPeriod(c)}</strong></div></div>
    <nav class="tabs" aria-label="Phần trong hồ sơ">${detailTabs.map(tab=>`<button type="button" class="tab" data-action="tab" data-key="${tab}" ${state.tab===tab?'aria-current="page"':''}>${tab}</button>`).join('')}</nav>${contents}</section>`;
}
function reportPage() {
  const rows=reportRows();
  return `${heading('Báo cáo','Tổng hợp hồ sơ đã ghi sổ theo kỳ thống kê.',state.report==='04'?'':btn('Tải bảng minh họa','export',{symbol:'import'}))}
    <div class="split"><section class="pane">${paneHead('Kỳ báo cáo')}<form id="report-form" class="inset" novalidate><div class="fields">
      ${field('Biểu mẫu','template',{value:state.report,values:Object.entries(reportNames).map(([n,name])=>[n,'Mẫu '+n+' · '+name]),wide:true,required:true})}
      ${field('Đơn vị','unit',{value:'Đơn vị nghiệp vụ 01',values:['Đơn vị nghiệp vụ 01'],wide:true})}
      ${field('Từ ngày','from',{value:state.reportFrom,type:'date',required:true})}
      ${field('Đến ngày','to',{value:state.reportTo,type:'date',required:true})}
      
    </div><div class="space"></div>${btn('Tính số liệu','run-report',{variant:'primary',symbol:'chart'})}</form>
    ${paneHead('Mẫu '+state.report+' · '+reportNames[state.report])}
    ${rows.length?table(['Chỉ tiêu','Kết quả'],rows.map(([name,value,type],i)=>`<tr><td>${escapeHtml(name)}</td><td class="num">${btn(type==='money'?currency(value):String(value),'drill',{key:i,variant:'plain'})}</td></tr>`)):empty('Cần nguồn dữ liệu Mẫu 04','Mẫu này sử dụng hồ sơ biện pháp xử lý hành chính chuyên biệt.')}
    <div class="pane-foot"><span class="caption">${displayDate(state.reportFrom)} – ${displayDate(state.reportTo)}</span><span class="caption">${rows.length} chỉ tiêu đang hiển thị</span></div>
    </section><aside class="pane">${paneHead('Đối soát số liệu')}<div class="inset stack-sm"><p class="muted">Mở một chỉ tiêu để tra hồ sơ nguồn. Kỳ báo cáo lấy theo ngày phát sinh của từng chỉ tiêu.</p>${state.report==='04'?'<div class="urgent-note">'+icon('alert')+'<span>Mẫu 04 cần dữ liệu chuyên biệt ngoài quyết định xử phạt trong sổ này.</span></div>':''}${btn('Xem quy tắc biểu mẫu','report-rules',{variant:'plain',symbol:'file'})}</div></aside></div>`;
}
function measureTable() {
  const rows=measureRows();
  return table(['Đối tượng','Biện pháp','Nhóm','Quyết định'],rows.length?rows.map(({c,index,group,name})=>
    `<tr><td><strong>${escapeHtml(subjects[c.subject].name)}</strong></td><td>${escapeHtml(name)}</td><td>${escapeHtml(group)}</td>
    <td>${btn(escapeHtml(c.decisionNo),'open-decision',{key:index,variant:'plain'})}</td></tr>`
  ):[`<tr><td colspan="4">${empty('Không tìm thấy biện pháp','Thử đổi từ khóa hoặc nhóm biện pháp.')}</td></tr>`],
  `<div class="pane-foot"><span class="count">${rows.length} lượt áp dụng</span></div>`);
}
function measuresPage() {
  const groups=['','Xử phạt bổ sung','Khắc phục hậu quả','Ngăn chặn'];
  return `${heading('Biện pháp áp dụng','Tổng hợp đối tượng và biện pháp từ các quyết định xử phạt đã lưu.')}
    <section class="pane"><div class="toolbar">
      <input id="measure-query" type="search" aria-label="Tìm đối tượng hoặc biện pháp" placeholder="Đối tượng, biện pháp, số QĐ" value="${escapeHtml(state.query)}">
      <label><span class="caption">Nhóm</span><select id="measure-filter">${groups.map(group=>`<option value="${group}" ${state.filter===group?'selected':''}>${group||'Tất cả'}</option>`).join('')}</select></label>
    </div>${measureTable()}</section>`;
}
function importPage() {
  return `${heading('Nhập dữ liệu','Nhập danh sách chi tiết từ tệp đã được chuẩn hóa.')}
    <section class="pane form-layout">${paneHead('Tệp nguồn')}<div class="inset"><label class="drop" id="drop-zone">${icon('import')}<strong>Kéo thả tệp dữ liệu vào đây</strong><span class="caption">Chọn tệp .xlsx hoặc .csv</span><input id="import-file" type="file" accept=".xlsx,.csv"></label>
    <div class="space"></div><div id="file-preview">${empty('Chưa chọn tệp','Xem ánh xạ và lỗi dòng trước khi xác nhận nhập.')}</div></div></section>`;
}
function settingsPage() {
  return `${heading('Danh mục & quản trị','Cấu hình nghiệp vụ và phạm vi sử dụng.')}<div class="split">
    <section class="pane">${paneHead('Danh mục nghiệp vụ')}${table(['Danh mục','Phạm vi'],[['Đơn vị và địa giới','Hiệu lực theo thời gian'],['Văn bản và điều khoản','Phiên bản căn cứ'],['Hình thức, biện pháp','Loại và điều kiện áp dụng'],['Biểu mẫu và kỳ báo cáo','Quy tắc tổng hợp']].map(([a,b])=>`<tr><td>${btn(a,'catalog',{variant:'plain',key:a})}</td><td>${b}</td></tr>`))}</section>
    <aside class="pane">${paneHead('Quyền và nhật ký')}<div class="inset links">${btn('Vai trò và phạm vi','catalog',{variant:'plain',key:'Vai trò và phạm vi',symbol:'shield'})}${btn('Nhật ký thao tác','catalog',{variant:'plain',key:'Nhật ký thao tác',symbol:'file'})}</div></aside></div>`;
}
function loginPage() {
  return `<div class="login">${heading('Đăng nhập','Sổ xử phạt của đơn vị')}<form id="login-form" class="pane" novalidate><div class="inset stack-sm">${field('Tên tài khoản','name',{required:true,placeholder:'Tên tài khoản nội bộ'})}${field('Mật khẩu','password',{type:'password',required:true})}${field('Đơn vị','unit',{values:['Đơn vị nghiệp vụ 01'],required:true})}</div><div class="form-foot"><span class="caption">Phiên minh họa</span>${btn('Vào sổ vụ việc','login',{variant:'primary'})}</div></form></div>`;
}

function showOverlay(title,content,actions='',side=false) {
  returnFocus=actionTrigger?.isConnected?actionTrigger:document.activeElement;
  overlay.toggleAttribute('data-side',side);
  overlay.innerHTML=`<div class="pane-head"><h2 id="overlay-title">${title}</h2><button type="button" class="ghost icon-button" data-action="close" aria-label="Đóng">${icon('close')}</button></div><div class="dialog-content">${content}</div><div class="form-foot"><span class="caption">${side?'* Trường bắt buộc':''}</span><div class="buttonbar">${btn('Đóng','close',{variant:'ghost'})}${actions}</div></div>`;
  overlay.showModal();
  const focus=overlay.querySelector('.dialog-content input,.dialog-content select,.dialog-content textarea');
  if (focus) focus.focus();
}
function addFile() {
  const form=`<form id="capture-form" novalidate><div class="fields">
    ${field('Tài liệu','document',{type:'file',required:true,wide:true})}
    ${field('Số bút lục','index')}
    ${field('Loại tài liệu','type',{values:['Biên bản','Quyết định','Tài liệu khác']})}
  </div></form>`;
  showOverlay('Thêm tài liệu hồ sơ',form,btn('Lưu vào hồ sơ','save-file',{variant:'primary'}),true);
}
function saveFile() {
  const form=document.querySelector('#capture-form');
  if (!validate(form)) return;
  const {document:file}=draftFrom(form);
  const c=current();
  c.files ||= [];
  c.files.push(file.name);
  overlay.close();
  render(true);
  toast('Đã lưu tài liệu trong phiên minh họa.');
}
function exportReport() {
  if(!reportRows().length)return;
  const safeCell = value => '"'+String(value).replaceAll('"','""')+'"';
  const csv=[['Mẫu','Chỉ tiêu','Kết quả'],...reportRows().map(([n,v])=>[state.report,n,v])].map(row=>row.map(safeCell).join(',')).join('\n');
  const url=URL.createObjectURL(new Blob(['\ufeff',csv],{type:'text/csv;charset=utf-8'}));
  const link=document.createElement('a');
  link.href=url;link.download='mau-'+state.report+'-minh-hoa.csv';link.click();
  setTimeout(()=>URL.revokeObjectURL(url),1500);
  toast('Đã tạo bảng CSV minh họa.');
}
const routes={work:workPage,subjects:subjectsPage,subject:subjectDetail,'subject-form':subjectForm,case:detailPage,'new-case':wizard,reports:reportPage,measures:measuresPage,import:importPage,settings:settingsPage,login:loginPage};
function render(keepPosition=false) {
  const scroll=workspace.scrollTop;
  nextField=0;
  navigation.innerHTML=navItems.map(([route,glyph,label],i)=>{
    const isCurrent=state.route===route||(route==='work'&&['case','new-case'].includes(state.route))||(route==='subjects'&&['subject','subject-form'].includes(state.route));
    return `${i===4?'<div class="nav-divider" aria-hidden="true"></div>':''}<button type="button" class="nav ${isCurrent?'active':''}" data-action="nav" data-key="${route}" aria-label="${label}" ${isCurrent?'aria-current="page"':''}>${icon(glyph)}<span>${label}</span></button>`;
  }).join('');
  workspace.innerHTML=routes[state.route]();
  if (keepPosition) workspace.scrollTop=scroll;
  else workspace.scrollTop=0;
}
function navigate(route,{reset=true,focus=true}={}) {
  if (!routes[route]) route='work';
  const changed=state.route!==route;
  if (reset&&changed){state.query='';state.filter='';}
  state.route=route;
  if (location.hash.slice(1)!==route) history.replaceState(null,'','#'+route);
  render();
  if (focus) workspace.focus({preventScroll:true});
}
function paintFilter(control) {
  if (state.route==='measures') {
    if (control.id==='measure-query') state.query=control.value;
    else state.filter=control.value;
    const next=document.createElement('div');
    next.innerHTML=measureTable();
    workspace.querySelector('.table-box').replaceWith(next.querySelector('.table-box'));
    workspace.querySelector('.pane-foot').replaceWith(next.querySelector('.pane-foot'));
    return;
  }
  if (state.route==='subjects') {
    if (control.id==='subject-query') state.query=control.value;
    else state.filter=control.value;
    const shell=workspace.querySelector('.table-box');
    const temp=document.createElement('div');
    temp.innerHTML=subjectsPage();
    shell.replaceWith(temp.querySelector('.table-box'));
    workspace.querySelector('.pane-foot').replaceWith(temp.querySelector('.pane-foot'));
  } else {
    if (control.id==='case-query') state.query=control.value;
    else state.filter=control.value;
    const box=workspace.querySelector('.table-box');
    const temp=document.createElement('div');
    if(state.route==='work'){
      const pane=workspace.querySelector('.split > aside');
      pane.outerHTML=inspector();
    }
    temp.innerHTML=caseTable();
    box.replaceWith(temp.querySelector('.table-box'));
    workspace.querySelector('.pane-foot').replaceWith(temp.querySelector('.pane-foot'));
  }
}
function drawFile(file) {
  if (!file) return;
  document.querySelector('#file-preview').innerHTML=`<div class="callout"><strong>${escapeHtml(file.name)}</strong><p>Đã chọn tệp. Cảnh minh họa chưa đọc dữ liệu của tệp.</p></div>`;
}
function createCase() {
  const w=state.wizard, hasDecision=w.outcome===fined;
  const id='VV-'+w.occurredOn.slice(0,4)+'-'+String(194+cases.length).padStart(4,'0');
  cases.push({
    id,subject:Number(w.party),sector:w.sector,occurredOn:w.occurredOn,occurredThroughOn:w.isRange?w.occurredThroughOn:'',location:w.location,
    source:w.source,unit:w.unit,outcome:w.outcome,notes:w.notes,resultNo:hasDecision?'':w.resultNo,reason:hasDecision?'':w.reason,
    decisionNo:hasDecision?w.decisionNo:'',issued:hasDecision?w.issued:'',issuer:hasDecision?w.issuer:'',
    signer:hasDecision?w.signer:'',signerTitle:hasDecision?w.signerTitle:'',form:hasDecision?w.form:'',
    fine:hasDecision&&w.form===forms[0]?Number(w.fine):0,behavior:hasDecision?w.behavior:'',
    basis:hasDecision?w.basis:'',extra:hasDecision?w.extra:'',remedy:hasDecision?w.remedy:'',
    preventive:hasDecision?w.preventive:'',preventiveReason:hasDecision?w.preventiveReason:'',circumstances:hasDecision?w.circumstances:'',
    minutes:w.hasMinutes?{no:w.minutesNo,on:w.minutesOn,maker:w.minutesMaker,place:w.minutesPlace,location:w.minutesLocation}:null
  });
  state.focus=cases.length-1;
  state.tab='Tổng quan';
  navigate('case');
  toast('Đã ghi sổ vụ việc minh họa.');
}
function syncWizard() {
  Object.assign(state.wizard,draftFrom(document.querySelector('#wizard')));
}
function validateWizardDates(form) {
  if (state.step!==2) return true;
  const values=draftFrom(form);
  if (!values.occurredThroughOn||values.occurredThroughOn>=values.occurredOn) return true;
  const end=form.elements.occurredThroughOn;
  end.setCustomValidity('Ngày kết thúc phải bằng hoặc sau ngày bắt đầu.');
  validate(form);
  end.setCustomValidity('');
  return false;
}
document.addEventListener('click',event=>{
  const target=event.target.closest('[data-action]');
  if(!target)return;
  const {action,key}=target.dataset;
  if (!overlay.open) actionTrigger=target;
  switch(action) {
    case 'nav':navigate(key);break;
    case 'reset-filter':state.query='';state.filter='';render(true);break;
    case 'select-case':state.focus=Number(key);render(true);workspace.querySelector('tr[data-chosen] button')?.focus();break;
    case 'open-case':state.focus=Number(key);state.tab='Tổng quan';navigate('case');break;
    case 'open-decision':state.focus=Number(key);state.tab='Quyết định';navigate('case');break;
    case 'open-subject':state.subject=Number(key);navigate('subject');break;
    case 'new-subject':state.formKind='Cá nhân';state.formDraft={};state.authorized=false;navigate('subject-form');break;
    case 'subject-kind':Object.assign(state.formDraft,draftFrom(document.querySelector('#subject-form')));state.formKind=key;render(true);break;
    case 'toggle-authorized':Object.assign(state.formDraft,draftFrom(document.querySelector('#subject-form')));state.authorized=!state.authorized;render(true);break;
    case 'save-subject': {
      const form=document.querySelector('#subject-form');
      if (!validate(form)) break;
      const d=draftFrom(form), org=state.formKind==='Tổ chức', idno=org?d.rep_idno:d.person_idno;
      if(!/^\d{12}$/.test(idno)) {const idInput=form.querySelector(org?'[name=rep_idno]':'[name=person_idno]');idInput.setCustomValidity('Nhập 12 chữ số');validate(form);idInput.setCustomValidity('');break;}
      state.subject=subjects.length;
      subjects.push({id:'ĐT-'+String(163+state.subject),name:org?d.orgName:d.person_name,kind:state.formKind,identity:org?'MSDN •••• '+(d.enterprise||'').slice(-4):'•••• •••• '+idno.slice(-4),address:org?d.hq||'—':d.person_permanent});
      navigate('subject');toast('Đã thêm đối tượng minh họa.');break;
    }
    case 'new-case':
      state.step=1;state.wizard=caseFields(key??'0');
      navigate('new-case');break;
    case 'wizard-back':syncWizard();state.step--;render();break;
    case 'wizard-next': {
      const form=document.querySelector('#wizard');
      if (!validate(form)||!validateWizardDates(form))break;
      syncWizard();
      if (state.step===3) createCase();
      else {state.step++;render();}
      break;
    }
    case 'tab':state.tab=key;render(true);workspace.querySelector('.tab[aria-current]')?.focus();break;
    case 'add-file':addFile();break;
    case 'save-file':saveFile();break;
    case 'close':overlay.close();break;
    case 'focus':event.preventDefault();document.getElementById(key)?.focus();break;
    case 'run-report': {
      const form=document.querySelector('#report-form');
      if(!validate(form))break;
      const d=draftFrom(form);
      if(d.from>d.to) {toast('Ngày kết thúc kỳ phải từ ngày bắt đầu kỳ trở đi.');break;}
      state.report=d.template;state.reportFrom=d.from;state.reportTo=d.to;render(true);break;
    }
    case 'export':exportReport();break;
case 'drill': {
      const [name,value,type,source]=reportRows()[Number(key)];
      showOverlay(escapeHtml(name),`<p class="sub">Mẫu ${state.report} · ${type==='money'?currency(value):value}</p><div class="space"></div>${source.length?table(['Hồ sơ nguồn','Thời gian vi phạm'],source.map(c=>`<tr><td>${escapeHtml(c.id)}</td><td>${violationPeriod(c)}</td></tr>`)):'<p>Không có hồ sơ nguồn trong kỳ đã chọn.</p>'}`);break;
    }
    case 'report-rules':showOverlay('Quy tắc biểu mẫu','<p>Chọn mẫu và kỳ. Đếm vụ, đối tượng, quyết định hoặc dòng thu theo chỉ tiêu đã duyệt. Các quyết định có nhiều biện pháp có thể xuất hiện ở nhiều nhóm.</p>');break;
    case 'catalog':showOverlay(escapeHtml(key),'<p>Thiết lập theo phiên bản, ngày hiệu lực và phạm vi đơn vị. Chỉ người có quyền mới xác nhận thay đổi.</p>');break;
    case 'login':{const form=document.querySelector('#login-form');if(validate(form))navigate('work');break;}
    default:break;
  }
});
document.addEventListener('input',event=>{if(['case-query','subject-query','measure-query'].includes(event.target.id))paintFilter(event.target);});
document.addEventListener('change',event=>{
  if(['case-filter','subject-filter','measure-filter'].includes(event.target.id))paintFilter(event.target);
  if(event.target.id==='import-file')drawFile(event.target.files[0]);
if (event.target.closest('#wizard')&&(['has-minutes','has-range'].includes(event.target.id)||['form','outcome'].includes(event.target.name))) {
    const {id,name,checked}=event.target;
    syncWizard();
    if(id==='has-minutes') state.wizard.hasMinutes=checked;
    if(id==='has-range') {
      state.wizard.isRange=checked;
      if(checked&&!state.wizard.occurredThroughOn) state.wizard.occurredThroughOn=state.wizard.occurredOn;
    }
    render(true);
    workspace.querySelector(id.startsWith('has-')?'#'+id:'[name="'+name+'"]')?.focus({preventScroll:true});
  }
});
for(const type of ['dragover','dragleave','drop'])document.addEventListener(type,event=>{
  const zone=event.target.closest('#drop-zone');
  if(!zone)return;
  event.preventDefault();zone.classList.toggle('over',type==='dragover');
  if(type==='drop')drawFile(event.dataTransfer.files[0]);
});
document.addEventListener('keydown',event=>{
  if((event.ctrlKey||event.metaKey)&&event.key.toLowerCase()==='k'){event.preventDefault();globalInput.focus();}
});
document.addEventListener('submit',event=>{
  event.preventDefault();
  const primary=event.target.querySelector('.primary[data-action]');
  if(primary)primary.click();
});
globalInput.addEventListener('keydown',event=>{
  if(event.key==='Enter'){
    event.preventDefault();state.query=globalInput.value;state.filter='';navigate('work',{reset:false});
  }
});
overlay.addEventListener('close',()=>{if(returnFocus?.isConnected)returnFocus.focus();});
document.querySelector('#account').addEventListener('click',()=>navigate(state.route==='login'?'work':'login'));
document.querySelector('#theme').addEventListener('click',()=>{
  const root=document.documentElement;
  root.dataset.theme=root.dataset.theme==='dark'?'light':'dark';
});
document.querySelector('#brand-icon').innerHTML=icon('book');
document.querySelector('#search-icon').innerHTML=icon('search');
document.querySelector('#theme').innerHTML=icon('moon');
function openHash() {
  const hash=decodeURIComponent(location.hash.slice(1));
  if(hash==='case-qd'){state.tab='Quyết định';navigate('case',{focus:false});}
  else if(hash==='org'){state.formKind='Tổ chức';navigate('subject-form',{focus:false});}
  else if(hash==='report-04'){state.report='04';navigate('reports',{focus:false});}
  else navigate(hash||'work',{focus:false});
}
window.addEventListener('hashchange',openHash);
openHash();
