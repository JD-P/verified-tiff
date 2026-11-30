/* Public metadata ABI. Field values are converted and bounds checked in Rust.
 * Registration and C varargs handling remain explicitly unverified. */
enum vt_get_shape {
  VT_GET_SCALAR=1,VT_GET_POINTER=2,VT_GET_COUNT16=3,VT_GET_COUNT32=4,
  VT_GET_STRILE=5,VT_GET_PAIR=6,VT_GET_TRANSFER=7,VT_GET_COLORMAP=8,
  VT_GET_INT=9,VT_GET_SCALAR_REPEAT=10,VT_GET_SCALAR_MIN=11,
  VT_GET_SCALAR_MAX=12
};
enum vt_set_shape {
  VT_SET_UNSUPPORTED=0,VT_SET_SCALAR=1,VT_SET_POINTER=2,
  VT_SET_COUNT16=3,VT_SET_COUNT32=4,VT_SET_ASCII=5,VT_SET_PAIR=6,
  VT_SET_TRANSFER=7,VT_SET_COLORMAP=8,VT_SET_MODE=9
};
enum vt_default_rule {
  VT_DEFAULT_NONE=0,VT_DEFAULT_EMPTY=1,VT_DEFAULT_WHITEPOINT=2,
  VT_DEFAULT_LUMA=3,VT_DEFAULT_REFERENCE=4,VT_DEFAULT_STONITS=5
};
enum vt_value_rule {VT_VALUE_TYPED=0,VT_VALUE_NORMALIZED=1};
struct _TIFFField {
  uint32_t tag;
  TIFFDataType type;
  int read_count,write_count,pass_count,size,count_size,custom;
  const char *name;
  TIFFDataType kind;
  int array,anonymous;
  uint8_t get_shape,set_shape,default_rule,value_rule;
};
#include "field_schemas.inc"
struct vt_field_node {struct vt_field_node *next; TIFFField f; unsigned dir; size_t charge; char name[];};
static void invalidate_tag_list(TIFF *t){
  if(t->tag_list){
    vt_mem_release(t->state,t->tag_list_charge);
    free(t->tag_list);
  }
  t->tag_list=NULL;t->tag_count=0;t->tag_list_charge=0;t->tag_list_valid=0;
}
static _Atomic(TIFFExtendProc) tag_extender;
TIFFExtendProc TIFFSetTagExtender(TIFFExtendProc p){return atomic_exchange(&tag_extender,p);}
static const TIFFField *static_field(TIFF *t,uint32_t tag){
  const TIFFField *a=tiffFields;size_t n=sizeof(tiffFields)/sizeof(*a);
  if(t->directory_kind==1){a=exifFields;n=sizeof(exifFields)/sizeof(*a);}
  if(t->directory_kind==2){a=gpsFields;n=sizeof(gpsFields)/sizeof(*a);}
  for(size_t i=0;i<n;i++)if(a[i].tag==tag)return a+i;
  return NULL;
}
static const TIFFField *lookup_field(TIFF *t,uint32_t tag){
  for(struct vt_field_node *p=t->fields;p;p=p->next)
    if(p->dir==t->directory_kind&&p->f.tag==tag)return &p->f;
  return static_field(t,tag);
}
static int add_field(TIFF *t,TIFFField f){
  if(t->field_count>=4096){fail(t,EFBIG,"TIFFMergeFieldInfo","field registration limit");t->field_error=1;return 0;}
  size_t n=strnlen(f.name,4096);if(n==4096){fail(t,EINVAL,"TIFFMergeFieldInfo","field name too long");t->field_error=1;return 0;}
  size_t charge=sizeof(struct vt_field_node)+n+1;
  if(!vt_mem_claim(t->state,charge)){bridge_fail(t,"TIFFMergeFieldInfo");t->field_error=1;return 0;}
  struct vt_field_node *p=malloc(charge);
  if(!p){vt_mem_release(t->state,charge);fail(t,ENOMEM,"TIFFMergeFieldInfo","allocation failed");t->field_error=1;return 0;}
  memcpy(p->name,f.name,n+1);p->f=f;p->f.name=p->name;p->dir=t->directory_kind;p->charge=charge;
  p->next=t->fields;t->fields=p;t->field_count++;invalidate_tag_list(t);return 1;
}
static void free_fields(TIFF *t){
  invalidate_tag_list(t);
  while(t->fields){struct vt_field_node *p=t->fields;t->fields=p->next;vt_mem_release(t->state,p->charge);free(p);}t->field_count=0;
}
static TIFFDataType host_type(TIFFDataType type){
  return (TIFFDataType)vt_host_type((uint16_t)type);
}
static uint8_t dynamic_get_shape(TIFFDataType kind,int pass,int count_size,int array){
  if(pass)return count_size==4?VT_GET_COUNT32:VT_GET_COUNT16;
  return array||kind==TIFF_ASCII?VT_GET_POINTER:VT_GET_SCALAR;
}
static uint8_t dynamic_set_shape(TIFFDataType kind,int pass,int count_size,int array){
  if(pass)return count_size==4?VT_SET_COUNT32:VT_SET_COUNT16;
  if(kind==TIFF_ASCII)return VT_SET_ASCII;
  return array?VT_SET_POINTER:VT_SET_SCALAR;
}
int TIFFMergeFieldInfo(TIFF *t,const TIFFFieldInfo info[],uint32_t n){
  if(!valid(t,__func__))return -1;
  struct vt_field_node *head=t->fields;
  if((!info&&n)||n>4096){fail(t,EINVAL,__func__,"invalid field array");goto rollback;}
  for(uint32_t i=0;i<n;i++){
    const TIFFFieldInfo *x=info+i;
    if(lookup_field(t,x->field_tag))continue;
    TIFFDataType kind=host_type(x->field_type);int size=TIFFDataWidth(kind);
    if(!x->field_name||!size||x->field_tag>65535||!vt_field_registration((uint16_t)x->field_type,x->field_readcount,x->field_writecount,x->field_passcount)){fail(t,EINVAL,__func__,"invalid field definition");goto rollback;}
    int count_size=x->field_passcount?(x->field_readcount==TIFF_VARIABLE2?4:2):0;
    int array=x->field_passcount||x->field_readcount!=1||kind==TIFF_ASCII;
    TIFFField f={x->field_tag,x->field_type,x->field_readcount,x->field_writecount,x->field_passcount,size,count_size,x->field_bit==FIELD_CUSTOM,x->field_name,kind,array,0,dynamic_get_shape(kind,x->field_passcount,count_size,array),dynamic_set_shape(kind,x->field_passcount,count_size,array),VT_DEFAULT_NONE,VT_VALUE_TYPED};
    if(!add_field(t,f))goto rollback;
  }
  return 0; /* libtiff's legacy registration API returns zero on success. */
rollback:
  while(t->fields!=head){struct vt_field_node *p=t->fields;t->fields=p->next;t->field_count--;vt_mem_release(t->state,p->charge);free(p);}
  t->field_error=1;return -1;
}
static const TIFFField *resolve_field(TIFF *t,uint32_t tag){
  const TIFFField *f=lookup_field(t,tag);if(f)return f;
  uint16_t kind=0;size_t n=0;
  if(tag>65535||!vt_field(t->state,tag,&kind,&n))return NULL;
  char name[32];snprintf(name,sizeof(name),"Tag %u",tag);
  TIFFDataType host=host_type((TIFFDataType)kind);
  TIFFField v={tag,(TIFFDataType)kind,-3,-3,1,TIFFDataWidth(host),4,1,name,host,1,1,VT_GET_COUNT32,VT_SET_COUNT32,VT_DEFAULT_NONE,VT_VALUE_TYPED};
  if(!add_field(t,v))return NULL;
  return &t->fields->f;
}
static int initialise_fields(TIFF *t,unsigned kind){
  invalidate_tag_list(t);t->directory_kind=kind;t->field_error=0;
  if(kind==0){t->methods.vgetfield=default_getfield;t->methods.vsetfield=default_setfield;t->methods.printdir=NULL;TIFFExtendProc f=atomic_load(&tag_extender);if(f)f(t);}
  return !t->field_error;
}
const TIFFField *TIFFFindField(TIFF *t,uint32_t tag,TIFFDataType type){
  if(!valid(t,__func__))return NULL;
  const TIFFField *f=resolve_field(t,tag);
  return f&&(type==TIFF_ANY||type==f->type)?f:NULL;
}
const TIFFField *TIFFFieldWithTag(TIFF *t,uint32_t tag){return TIFFFindField(t,tag,TIFF_ANY);}
const TIFFField *TIFFFieldWithName(TIFF *t,const char *name){
  if(!valid(t,__func__)||!name)return NULL;
  for(struct vt_field_node *p=t->fields;p;p=p->next)if(p->dir==t->directory_kind&&!strcmp(p->f.name,name))return &p->f;
  const TIFFField *a=tiffFields;size_t n=sizeof(tiffFields)/sizeof(*a);
  if(t->directory_kind==1){a=exifFields;n=sizeof(exifFields)/sizeof(*a);}
  if(t->directory_kind==2){a=gpsFields;n=sizeof(gpsFields)/sizeof(*a);}
  for(size_t i=0;i<n;i++)if(!strcmp(a[i].name,name))return a+i;
  return NULL;
}
uint32_t TIFFFieldTag(const TIFFField *f){return f?f->tag:0;}
const char *TIFFFieldName(const TIFFField *f){return f?f->name:NULL;}
TIFFDataType TIFFFieldDataType(const TIFFField *f){return f?f->type:TIFF_NOTYPE;}
int TIFFFieldPassCount(const TIFFField *f){return f?f->pass_count:0;}
int TIFFFieldReadCount(const TIFFField *f){return f?f->read_count:0;}
int TIFFFieldWriteCount(const TIFFField *f){return f?f->write_count:0;}
int TIFFFieldSetGetSize(const TIFFField *f){return f?f->size:0;}
int TIFFFieldSetGetCountSize(const TIFFField *f){return f?f->count_size:0;}
int TIFFFieldIsAnonymous(const TIFFField *f){return f?f->anonymous:0;}
static int build_tag_list(TIFF *t){
  if(t->tag_list_valid)return 1;
  uint64_t stored=vt_info(t->state,15);
  if(stored==UINT64_MAX){bridge_fail(t,"TIFFGetTagList");return 0;}
  if(stored>4096){fail(t,EFBIG,"TIFFGetTagList","metadata tag limit");return 0;}
  size_t n=(size_t)stored,bytes=n*sizeof(uint32_t);uint32_t *list=NULL;
  if(bytes){
    if(!vt_mem_claim(t->state,bytes)){bridge_fail(t,"TIFFGetTagList");return 0;}
    list=malloc(bytes);
    if(!list){vt_mem_release(t->state,bytes);fail(t,ENOMEM,"TIFFGetTagList","allocation failed");return 0;}
  }
  size_t count=0;
  for(size_t i=0;i<n;i++){
    uint32_t tag=vt_tag(t->state,i);
    if(tag>UINT16_MAX){free(list);vt_mem_release(t->state,bytes);fail(t,EINVAL,"TIFFGetTagList","invalid metadata tag");return 0;}
    const TIFFField *f=lookup_field(t,tag);
    if(!f||f->custom)list[count++]=tag;
  }
  t->tag_list=list;t->tag_count=count;t->tag_list_charge=bytes;t->tag_list_valid=1;return 1;
}
int TIFFGetTagListCount(TIFF *t){
  if(!valid(t,__func__)||!build_tag_list(t))return 0;
  return (int)t->tag_count;
}
uint32_t TIFFGetTagListEntry(TIFF *t,int index){
  if(!valid(t,__func__)||index<0||!build_tag_list(t)||(size_t)index>=t->tag_count)return UINT32_MAX;
  return t->tag_list[index];
}
static int image_extras(TIFF *t,uint16_t *count,uint16_t **out,const char *module){
  if(t->directory_kind){fail(t,EINVAL,module,"image metadata requested in a custom directory");return 0;}
  const uint8_t *data=NULL;size_t n=0;int r=vt_typed(t->state,TIFFTAG_EXTRASAMPLES,TIFF_SHORT,&data,&n);
  if(r<0){bridge_fail(t,module);return 0;}
  if(!r){*count=0;*out=NULL;return 1;}
  if(n>UINT16_MAX){fail(t,EINVAL,module,"ExtraSamples count overflow");return 0;}
  *count=(uint16_t)n;*out=(uint16_t*)data;return 1;
}
static int colormap_base(TIFF *t,const uint16_t **out,size_t *count,const char *module){
  if(t->directory_kind){fail(t,EINVAL,module,"image metadata requested in a custom directory");return 0;}
  size_t n=0;const uint16_t *p=vt_array(t->state,TIFFTAG_COLORMAP,&n);
  if(!p||!n)return 0;
  uint16_t bits=0;if(!image_u16(t,TIFFTAG_BITSPERSAMPLE,&bits,module))return 0;
  if(bits>16||n!=3*((size_t)1<<bits)){fail(t,EINVAL,module,"invalid ColorMap length");return 0;}
  *out=p;*count=n;return 1;
}
static int image_colormap(TIFF *t,uint16_t **red,uint16_t **green,uint16_t **blue,const char *module){
  const uint16_t *p=NULL;size_t n=0;if(!colormap_base(t,&p,&n,module))return 0;
  *red=(uint16_t*)p;*green=(uint16_t*)p+n/3;*blue=(uint16_t*)p+2*n/3;return 1;
}
static int unsigned_value(TIFF *t,TIFFDataType kind,uint64_t raw,struct vt_public_value *v,const char *module){
  v->count=1;
  switch(kind){
    case TIFF_BYTE:case TIFF_UNDEFINED:
      if(raw>UINT8_MAX)break;
      v->storage.u8=(uint8_t)raw;v->data=&v->storage.u8;return 1;
    case TIFF_SHORT:
      if(raw>UINT16_MAX)break;
      v->storage.u16[0]=(uint16_t)raw;v->data=(const uint8_t*)&v->storage.u16[0];return 1;
    case TIFF_LONG:case TIFF_IFD:
      if(raw>UINT32_MAX)break;
      v->storage.u32=(uint32_t)raw;v->data=(const uint8_t*)&v->storage.u32;return 1;
    case TIFF_LONG8:case TIFF_IFD8:
      v->storage.u64=raw;v->data=(const uint8_t*)&v->storage.u64;return 1;
    default:fail(t,EINVAL,module,"non-integer scalar contract");return 0;
  }
  fail(t,EINVAL,module,"metadata width mismatch");return 0;
}
static int unsigned_kind(TIFFDataType kind){
  switch(kind){
    case TIFF_BYTE:case TIFF_UNDEFINED:case TIFF_SHORT:case TIFF_LONG:
    case TIFF_IFD:case TIFF_LONG8:case TIFF_IFD8:return 1;
    default:return 0;
  }
}
static int transfer_value(TIFF *t,int def,struct vt_public_value *v,const char *module){
  uint16_t bits=1,ch=1,extras=0,*extra=NULL;
  if(!image_u16(t,TIFFTAG_BITSPERSAMPLE,&bits,module)||!image_u16(t,TIFFTAG_SAMPLESPERPIXEL,&ch,module)||!image_extras(t,&extras,&extra,module))return 0;
  (void)extra;if(bits==0||bits>16||extras>ch){fail(t,EINVAL,module,"transfer function geometry");return 0;}
  size_t curve=(size_t)1<<bits,n=0;const uint8_t *data=NULL;int many=ch-extras>1;
  int r=vt_typed(t->state,TIFFTAG_TRANSFERFUNCTION,TIFF_SHORT,&data,&n);
  if(r<0){bridge_fail(t,module);return 0;}
  if(!r){
    if(!def)return 0;
    v->used_default=1;
    size_t total=curve*(many?3u:1u);
    if(t->transfer_count!=total){
      size_t bytes=total*sizeof(uint16_t);if(!vt_mem_claim(t->state,bytes)){bridge_fail(t,module);return 0;}
      uint16_t *p=malloc(bytes);if(!p){vt_mem_release(t->state,bytes);fail(t,ENOMEM,module,"transfer table allocation");return 0;}
      for(size_t i=0;i<curve;i++)p[i]=(uint16_t)floor(65535.*pow((double)i/(double)(curve-1),2.2)+0.5);
      if(many){memcpy(p+curve,p,curve*sizeof(uint16_t));memcpy(p+2*curve,p,curve*sizeof(uint16_t));}
      if(t->default_transfer){vt_mem_release(t->state,t->transfer_count*sizeof(uint16_t));free(t->default_transfer);}
      t->default_transfer=p;t->transfer_count=total;
    }
    data=(const uint8_t*)t->default_transfer;n=total;
  }
  if(n!=curve&&!(many&&n==3*curve)){fail(t,EINVAL,module,"transfer table length");return 0;}
  v->data=data;v->count=n;v->channels=many?3:1;v->channel_stride=n==3*curve?curve:0;return 1;
}
static int default_value(TIFF *t,const TIFFField *f,struct vt_public_value *v,const char *module){
  static const float white[]={D50_X0/(D50_X0+D50_Y0+D50_Z0),D50_Y0/(D50_X0+D50_Y0+D50_Z0)};
  static const float luma[]={0.299f,0.587f,0.114f};
  switch(f->default_rule){
    case VT_DEFAULT_EMPTY:v->data=NULL;v->count=0;return 1;
    case VT_DEFAULT_WHITEPOINT:v->data=(const uint8_t*)white;v->count=2;return 1;
    case VT_DEFAULT_LUMA:v->data=(const uint8_t*)luma;v->count=3;return 1;
    case VT_DEFAULT_REFERENCE:{
      uint16_t bits=1,photo=1;if(!image_u16(t,TIFFTAG_BITSPERSAMPLE,&bits,module)||!image_u16(t,TIFFTAG_PHOTOMETRIC,&photo,module))return 0;
      float top=(float)(pow(2.,bits)-1.);for(int i=0;i<6;i++)t->default_reference[i]=(i%2)?top:0.;
      if(photo==PHOTOMETRIC_YCBCR){t->default_reference[1]=t->default_reference[3]=t->default_reference[5]=255.;t->default_reference[2]=t->default_reference[4]=128.;}
      v->data=(const uint8_t*)t->default_reference;v->count=6;return 1;
    }
    case VT_DEFAULT_STONITS:v->storage.d=1.;v->data=(const uint8_t*)&v->storage.d;v->count=1;return 1;
    default:return 0;
  }
}
static int load_field_value(TIFF *t,uint32_t tag,int def,const TIFFField **field,struct vt_public_value *v,const char *module){
  memset(v,0,sizeof(*v));const TIFFField *f=resolve_field(t,tag);if(!f)return 0;*field=f;
  switch(f->get_shape){
    case VT_GET_STRILE:{
      if(t->directory_kind||((tag==TIFFTAG_TILEOFFSETS||tag==TIFFTAG_TILEBYTECOUNTS)!=TIFFIsTiled(t)))return 0;
      size_t n=0;const void *p=vt_array(t->state,tag,&n);if(!p||!n)return 0;v->data=p;v->count=n;return 1;
    }
    case VT_GET_PAIR:{
      int r=vt_pair(t->state,tag,def,v->storage.u16);if(r<0){bridge_fail(t,module);return 0;}if(!r)return 0;
      v->data=(const uint8_t*)v->storage.u16;v->count=2;return 1;
    }
    case VT_GET_TRANSFER:return transfer_value(t,def,v,module);
    case VT_GET_COLORMAP:{
      const uint16_t *p=NULL;size_t n=0;if(!colormap_base(t,&p,&n,module))return 0;v->data=(const uint8_t*)p;v->count=n;return 1;
    }
    case VT_GET_INT:{
      uint64_t raw=0;int r=vt_scalar(t->state,tag,def,&raw);if(r<0){bridge_fail(t,module);return 0;}if(!r||raw>INT_MAX){if(r)fail(t,EINVAL,module,"metadata width mismatch");return 0;}
      v->storage.i32=(int32_t)raw;v->data=(const uint8_t*)&v->storage.i32;v->count=1;return 1;
    }
    default:break;
  }
  vt_field_view view={0};int r=vt_get_field_view(t->state,tag,(uint16_t)f->kind,f->read_count,f->get_shape,(size_t)f->size,&view);
  if(r<0){bridge_fail(t,module);return 0;}
  if(r){
    if(view.plan!=f->get_shape){fail(t,EINVAL,module,"invalid typed field view");return 0;}
    if(f->get_shape==VT_GET_SCALAR_REPEAT||f->get_shape==VT_GET_SCALAR_MIN||f->get_shape==VT_GET_SCALAR_MAX){
      if(view.count!=1){fail(t,EINVAL,module,"invalid aggregate field view");return 0;}
      memcpy(&v->storage,&view.inline_value,(size_t)f->size);v->data=(const uint8_t*)&v->storage;v->count=1;
    }else{
      if((view.count&&!view.data)||
         (f->get_shape==VT_GET_SCALAR&&view.count!=1)||
         (f->get_shape==VT_GET_COUNT16&&view.count>UINT16_MAX)||
         (f->get_shape==VT_GET_COUNT32&&view.count>UINT32_MAX)||
         (f->read_count>0&&f->kind!=TIFF_ASCII&&view.count!=(size_t)f->read_count)){
        fail(t,EINVAL,module,"invalid typed field view");return 0;
      }
      v->data=view.data;v->count=view.count;
    }
    if(f->value_rule==VT_VALUE_NORMALIZED){
      uint64_t raw=0;int normalized=vt_scalar(t->state,tag,0,&raw);if(normalized<0){bridge_fail(t,module);return 0;}if(!normalized)return 0;
      return unsigned_value(t,f->kind,raw,v,module);
    }
    return 1;
  }
  if(def&&!t->directory_kind&&static_field(t,tag)==f&&
     (f->get_shape==VT_GET_SCALAR||f->get_shape==VT_GET_SCALAR_REPEAT)&&
     unsigned_kind(f->kind)){
    uint64_t raw=0;int normalized=vt_scalar(t->state,tag,1,&raw);if(normalized<0){bridge_fail(t,module);return 0;}if(normalized)return unsigned_value(t,f->kind,raw,v,module);
  }
  return def&&!t->directory_kind?default_value(t,f,v,module):0;
}
static int publish_scalar(TIFF *t,TIFFDataType kind,const uint8_t *data,va_list ap,const char *module){
#define VT_PUBLISH_SCALAR(T) do{T *out=va_arg(ap,T*);if(!out)break;memcpy(out,data,sizeof(T));return 1;}while(0)
  switch(kind){
    case TIFF_BYTE:case TIFF_UNDEFINED:VT_PUBLISH_SCALAR(uint8_t);break;
    case TIFF_SBYTE:VT_PUBLISH_SCALAR(int8_t);break;
    case TIFF_SHORT:VT_PUBLISH_SCALAR(uint16_t);break;
    case TIFF_SSHORT:VT_PUBLISH_SCALAR(int16_t);break;
    case TIFF_LONG:case TIFF_IFD:VT_PUBLISH_SCALAR(uint32_t);break;
    case TIFF_SLONG:VT_PUBLISH_SCALAR(int32_t);break;
    case TIFF_LONG8:case TIFF_IFD8:VT_PUBLISH_SCALAR(uint64_t);break;
    case TIFF_SLONG8:VT_PUBLISH_SCALAR(int64_t);break;
    case TIFF_FLOAT:VT_PUBLISH_SCALAR(float);break;
    case TIFF_DOUBLE:VT_PUBLISH_SCALAR(double);break;
    default:break;
  }
#undef VT_PUBLISH_SCALAR
  fail(t,EINVAL,module,"null output or metadata width mismatch");return 0;
}
static int publish_field_value(TIFF *t,const TIFFField *f,const struct vt_public_value *v,va_list ap,int def,const char *module){
  switch(f->get_shape){
    case VT_GET_SCALAR:case VT_GET_SCALAR_REPEAT:case VT_GET_SCALAR_MIN:case VT_GET_SCALAR_MAX:return publish_scalar(t,f->kind,v->data,ap,module);
    case VT_GET_POINTER:{
      if(f->kind==TIFF_ASCII){char **out=va_arg(ap,char**);if(!out)break;*out=(char*)v->data;return 1;}
      void **out=va_arg(ap,void**);if(!out)break;*out=(void*)v->data;return 1;
    }
    case VT_GET_COUNT16:{uint16_t *count=va_arg(ap,uint16_t*);void **out=va_arg(ap,void**);if(!count||!out||v->count>UINT16_MAX)break;*count=(uint16_t)v->count;*out=(void*)v->data;return 1;}
    case VT_GET_COUNT32:{uint32_t *count=va_arg(ap,uint32_t*);void **out=va_arg(ap,void**);if(!count||!out||v->count>UINT32_MAX)break;*count=(uint32_t)v->count;*out=(void*)v->data;return 1;}
    case VT_GET_STRILE:{uint64_t **out=va_arg(ap,uint64_t**);if(!out)break;*out=(uint64_t*)v->data;return 1;}
    case VT_GET_PAIR:{uint16_t *a=va_arg(ap,uint16_t*),*b=va_arg(ap,uint16_t*);if(!a||!b)break;*a=v->storage.u16[0];*b=v->storage.u16[1];return 1;}
    case VT_GET_TRANSFER:{
      uint16_t **a=va_arg(ap,uint16_t**);if(!a)break;*a=(uint16_t*)v->data;
      /* libtiff's historical ABI consumes one defaulted output for a
       * single-channel image, but the ordinary getter always consumes three. */
      if(def&&v->used_default&&v->channels==1)return 1;
      uint16_t **b=va_arg(ap,uint16_t**),**c=va_arg(ap,uint16_t**);if(!b||!c)break;
      if(v->channels==3){*b=(uint16_t*)v->data+v->channel_stride;*c=(uint16_t*)v->data+2*v->channel_stride;}
      else{*b=NULL;*c=NULL;}return 1;
    }
    case VT_GET_COLORMAP:{
      uint16_t **a=va_arg(ap,uint16_t**),**b=va_arg(ap,uint16_t**),**c=va_arg(ap,uint16_t**);if(!a||!b||!c)break;
      *a=(uint16_t*)v->data;*b=(uint16_t*)v->data+v->count/3;*c=(uint16_t*)v->data+2*v->count/3;return 1;
    }
    case VT_GET_INT:{int *out=va_arg(ap,int*);if(!out)break;*out=v->storage.i32;return 1;}
    default:break;
  }
  fail(t,EINVAL,module,"null output or metadata width mismatch");return 0;
}
static int generic_getfield(TIFF *t,uint32_t tag,va_list ap,int def){
  const TIFFField *f=NULL;struct vt_public_value v;
  if(!load_field_value(t,tag,def,&f,&v,"TIFFGetField"))return 0;
  return publish_field_value(t,f,&v,ap,def,"TIFFGetField");
}
int VTIFFGetFieldView(TIFF *t,uint32_t tag,int defaulted,VTIFFFieldView *out){
  if(!valid(t,__func__)||!out||(defaulted!=0&&defaulted!=1)){if(t&&out)fail(t,EINVAL,__func__,"invalid field-view arguments");return 0;}
  const TIFFField *f=NULL;struct vt_public_value value;
  if(!load_field_value(t,tag,defaulted,&f,&value,__func__))return 0;
  VTIFFFieldView next={0};next.tag=tag;next.type=f->kind;next.count=value.count;next.data=value.data;
  if(f->get_shape==VT_GET_SCALAR||f->get_shape==VT_GET_SCALAR_REPEAT||
     f->get_shape==VT_GET_SCALAR_MIN||f->get_shape==VT_GET_SCALAR_MAX||
     f->get_shape==VT_GET_PAIR||f->get_shape==VT_GET_INT){
    int width=TIFFDataWidth(f->kind);
    if(width<=0){fail(t,EINVAL,__func__,"invalid inline field type");return 0;}
    /* load_field_value fixes every inline shape at one element except pairs,
     * which are exactly two.  Copy that shape-derived bound, not an
     * attacker-influenced count. */
    size_t inline_count=f->get_shape==VT_GET_PAIR?2u:1u;
    _Static_assert(sizeof(next.inline_value)>=2*sizeof(double),"inline field storage");
    memcpy(&next.inline_value,value.data,inline_count*(size_t)width);next.is_inline=1;next.data=NULL;
  }
  *out=next;if(out->is_inline)out->data=&out->inline_value;return 1;
}
static void unknown_warnings(TIFF *t){
  if(!t||!t->options.warn_unknown)return;
  size_t n=info(t,15);
  for(size_t i=0;i<n;i++){uint32_t tag=vt_tag(t->state,i);if(!lookup_field(t,tag))TIFFWarningExtR(t,"TIFFReadDirectory","Unknown field with tag %u",tag);}
}
int TIFFReadEXIFDirectory(TIFF *t,uint64_t off){
  if(!valid(t,__func__))return 0;
  if(!vt_custom_dir(t->state,off,1)){bridge_fail(t,__func__);return 0;}return initialise_fields(t,1);
}
int TIFFReadGPSDirectory(TIFF *t,uint64_t off){
  if(!valid(t,__func__))return 0;
  if(!vt_custom_dir(t->state,off,2)){bridge_fail(t,__func__);return 0;}return initialise_fields(t,2);
}
static int generic_setfield(TIFF *t,uint32_t tag,va_list ap){
  const TIFFField *f=lookup_field(t,tag);
  if(!f){fail(t,ENOSYS,"TIFFSetField","unregistered field");return 0;}
  TIFFDataType kind=f->kind;size_t count=1;const void *input=NULL;
  union {uint64_t u;int64_t i;double d;float f;uint32_t u32;int32_t i32;uint16_t u16;int16_t i16;uint8_t u8;int8_t i8;} scalar;
  uint16_t pair[2];
  if(f->set_shape==VT_SET_MODE){
    int mode=va_arg(ap,int);if(!vt_mode(t->state,tag,mode)){bridge_fail(t,"TIFFSetField");return 0;}return 1;
  }
  if(f->set_shape==VT_SET_PAIR){pair[0]=(uint16_t)va_arg(ap,int);pair[1]=(uint16_t)va_arg(ap,int);count=2;kind=TIFF_SHORT;input=pair;}
  else if(f->set_shape==VT_SET_COLORMAP){
    uint16_t bits=1;if(!image_u16(t,TIFFTAG_BITSPERSAMPLE,&bits,"TIFFSetField"))return 0;if(bits>16){fail(t,EINVAL,"TIFFSetField","palette bit depth");return 0;}
    size_t n=(size_t)1<<bits,bytes=n*6;const uint16_t *a=va_arg(ap,const uint16_t*),*b=va_arg(ap,const uint16_t*),*c=va_arg(ap,const uint16_t*);
    if(!a||!b||!c)return 0;
    if(!vt_mem_claim(t->state,bytes)){bridge_fail(t,"TIFFSetField");return 0;}
    uint16_t *p=malloc(bytes);if(!p){vt_mem_release(t->state,bytes);fail(t,ENOMEM,"TIFFSetField","palette allocation");return 0;}
    memcpy(p,a,n*2);memcpy(p+n,b,n*2);memcpy(p+2*n,c,n*2);int ok=vt_put(t->state,tag,TIFF_SHORT,n*3,(const uint8_t*)p);free(p);vt_mem_release(t->state,bytes);if(!ok)bridge_fail(t,"TIFFSetField");else t->directory_written=0;return ok;
  }
  else if(f->set_shape==VT_SET_TRANSFER){
    uint16_t bits=1,ch=1,extras=0,*extra=NULL;
    if(!image_u16(t,TIFFTAG_BITSPERSAMPLE,&bits,"TIFFSetField")||!image_u16(t,TIFFTAG_SAMPLESPERPIXEL,&ch,"TIFFSetField")||!image_extras(t,&extras,&extra,"TIFFSetField"))return 0;
    (void)extra;if(bits==0||bits>16||extras>ch){fail(t,EINVAL,"TIFFSetField","transfer function geometry");return 0;}
    size_t curve=(size_t)1<<bits,tables=ch-extras>1?3:1,bytes=curve*tables*sizeof(uint16_t);
    const uint16_t *a=va_arg(ap,const uint16_t*),*b=NULL,*c=NULL;if(tables==3){b=va_arg(ap,const uint16_t*);c=va_arg(ap,const uint16_t*);}
    if(!a||(tables==3&&(!b||!c))){fail(t,EINVAL,"TIFFSetField","null transfer function");return 0;}
    if(!vt_mem_claim(t->state,bytes)){bridge_fail(t,"TIFFSetField");return 0;}
    uint16_t *p=malloc(bytes);if(!p){vt_mem_release(t->state,bytes);fail(t,ENOMEM,"TIFFSetField","transfer function allocation");return 0;}
    memcpy(p,a,curve*2);if(tables==3){memcpy(p+curve,b,curve*2);memcpy(p+2*curve,c,curve*2);}
    int ok=vt_put(t->state,tag,TIFF_SHORT,curve*tables,(const uint8_t*)p);free(p);vt_mem_release(t->state,bytes);
    if(!ok)bridge_fail(t,"TIFFSetField");else t->directory_written=0;return ok;
  }
  else if(f->set_shape==VT_SET_COUNT32){count=va_arg(ap,uint32_t);input=va_arg(ap,const void*);}
  else if(f->set_shape==VT_SET_COUNT16){count=(uint16_t)va_arg(ap,int);input=va_arg(ap,const void*);}
  else if(f->set_shape==VT_SET_ASCII){input=va_arg(ap,const char*);if(!input)return 0;count=strnlen(input,t->options.output);if(count==t->options.output){fail(t,EFBIG,"TIFFSetField","string limit");return 0;}count++;}
  else if(f->set_shape==VT_SET_POINTER){if(f->write_count<1){fail(t,ENOSYS,"TIFFSetField","unsized array convention");return 0;}count=(size_t)f->write_count;input=va_arg(ap,const void*);}
  else if(f->set_shape==VT_SET_UNSUPPORTED){fail(t,ENOSYS,"TIFFSetField","unsupported field convention");return 0;}
  else{
    if(f->set_shape!=VT_SET_SCALAR){fail(t,EINVAL,"TIFFSetField","invalid field contract");return 0;}
    switch(kind){
    case TIFF_BYTE:case TIFF_UNDEFINED:scalar.u8=(uint8_t)va_arg(ap,int);input=&scalar.u8;break;
    case TIFF_SBYTE:scalar.i8=(int8_t)va_arg(ap,int);input=&scalar.i8;break;
    case TIFF_SHORT:scalar.u16=(uint16_t)va_arg(ap,int);input=&scalar.u16;break;
    case TIFF_SSHORT:scalar.i16=(int16_t)va_arg(ap,int);input=&scalar.i16;break;
    case TIFF_LONG:case TIFF_IFD:scalar.u32=va_arg(ap,uint32_t);input=&scalar.u32;break;
    case TIFF_SLONG:scalar.i32=va_arg(ap,int32_t);input=&scalar.i32;break;
    case TIFF_LONG8:case TIFF_IFD8:scalar.u=va_arg(ap,uint64_t);input=&scalar.u;break;
    case TIFF_SLONG8:scalar.i=va_arg(ap,int64_t);input=&scalar.i;break;
    case TIFF_FLOAT:scalar.f=(float)va_arg(ap,double);input=&scalar.f;break;
    case TIFF_DOUBLE:scalar.d=va_arg(ap,double);input=&scalar.d;break;
    default:fail(t,ENOSYS,"TIFFSetField","field storage convention");return 0;
    }
  }
  if(count&&!input){fail(t,EINVAL,"TIFFSetField","null field input");return 0;}
  int ok=(f->type==TIFF_RATIONAL||f->type==TIFF_SRATIONAL)?vt_put_real(t->state,tag,(uint16_t)f->type,(uint16_t)kind,count,input):vt_put(t->state,tag,(uint16_t)kind,count,input);
  if(!ok)bridge_fail(t,"TIFFSetField");else t->directory_written=0;return ok;
}
