/* Bounded single-directory TIFF writer. Codec work and complete-file assembly
 * happen in private, allocation-accounted Rust buffers. Only a complete image
 * reaches these callbacks; a failing external write can still leave a partial
 * destination, exactly as it can in upstream libtiff. */
int TIFFWriteCheck(TIFF *t,int tiles,const char *module){
  (void)module;if(!valid(t,__func__))return 0;
  if(!(t->flags&4)){fail(t,EINVAL,__func__,"handle is not writable");return 0;}
  if(!vt_write_check(t->state)){bridge_fail(t,__func__);return 0;}
  if(!!tiles!=TIFFIsTiled(t)){fail(t,EINVAL,__func__,"strip/tile layout mismatch");return 0;}return 1;
}
static int writer_publish(TIFF *t,const uint8_t *p,size_t n){
  if(n>PTRDIFF_MAX){fail(t,EFBIG,"TIFFWriteDirectory","output size overflow");return 0;}
  if(t->write&&t->seek){
    if(t->seek(t->client,0,SEEK_SET)!=0){fail(t,EIO,"TIFFWriteDirectory","writer callback seek failed");return 0;}
    size_t at=0;while(at<n){size_t want=n-at;if(want>65536)want=65536;tmsize_t got=t->write(t->client,(void*)(p+at),(tmsize_t)want);if(got<=0||(size_t)got>want){fail(t,EIO,"TIFFWriteDirectory","writer callback failed");return 0;}at+=(size_t)got;}
    return 1;
  }
  if(t->fd<0){fail(t,ENOSYS,"TIFFWriteDirectory","no writer callback or file descriptor");return 0;}
  if(lseek(t->fd,0,SEEK_SET)!=0){fail(t,EIO,"TIFFWriteDirectory","file seek failed");return 0;}
  size_t at=0;while(at<n){size_t want=n-at;if(want>65536)want=65536;ssize_t got=write(t->fd,p+at,want);if(got<0&&errno==EINTR)continue;if(got<=0||(size_t)got>want){fail(t,EIO,"TIFFWriteDirectory","file write failed");return 0;}at+=(size_t)got;}
  if(ftruncate(t->fd,(off_t)n)){fail(t,EIO,"TIFFWriteDirectory","file truncate failed");return 0;}return 1;
}
int TIFFWriteDirectory(TIFF *t){
  if(!valid(t,__func__))return 0;
  if(!(t->flags&4)){fail(t,EINVAL,__func__,"handle is not writable");return 0;}
  size_t n=0;const uint8_t *p=vt_directory_bytes(t->state,&n);
  if(!p){bridge_fail(t,__func__);return 0;}
  if(!writer_publish(t,p,n))return 0;
  t->directory_written=1;return 1;
}
int TIFFFlush(TIFF *t){if(!valid(t,__func__))return 0;return (t->flags&4)&&!t->directory_written?TIFFWriteDirectory(t):1;}
int TIFFFlushData(TIFF *t){return TIFFFlush(t);}

static tmsize_t writer_segment(TIFF *t,uint32_t k,void *buf,tmsize_t n,int raw,int tiled,const char *name){
  if(!valid(t,name))return -1;
  if(n<0||(!buf&&n)){fail(t,EINVAL,name,"invalid source/size");return -1;}
  vt_image_geometry g;if(!image_geometry(t,&g,name))return -1;
  if((int)g.tiled!=tiled||k>=g.segments){fail(t,EINVAL,name,"invalid segment index/layout");return -1;}
  int64_t result=vt_write_segment(t->state,k,raw,(const uint8_t*)buf,(size_t)n);
  if(result<0){bridge_fail(t,name);return -1;}
  if(tiled){uint64_t across=(g.width-1)/g.block_width+1,down=(g.height-1)/g.block_height+1;t->tile=k;t->row=(uint32_t)(((k/across)%down)*g.block_height);}
  else{uint64_t per=(g.height-1)/g.block_height+1;t->strip=k;t->row=(uint32_t)((k%per)*g.block_height);}
  t->directory_written=0;return (tmsize_t)result;
}
tmsize_t TIFFWriteEncodedStrip(TIFF *t,uint32_t k,void *buf,tmsize_t n){return writer_segment(t,k,buf,n,0,0,__func__);}
tmsize_t TIFFWriteRawStrip(TIFF *t,uint32_t k,void *buf,tmsize_t n){return writer_segment(t,k,buf,n,1,0,__func__);}
tmsize_t TIFFWriteEncodedTile(TIFF *t,uint32_t k,void *buf,tmsize_t n){
  tmsize_t size=TIFFTileSize(t);if(size<=0)return -1;
  if(n<1||n>size)n=size;
  return writer_segment(t,k,buf,n,0,1,__func__);
}
tmsize_t TIFFWriteRawTile(TIFF *t,uint32_t k,void *buf,tmsize_t n){return writer_segment(t,k,buf,n,1,1,__func__);}
int TIFFWriteScanline(TIFF *t,void *buf,uint32_t row,uint16_t sample){
  if(!valid(t,__func__)||!TIFFWriteCheck(t,0,__func__))return -1;
  tmsize_t n=TIFFScanlineSize(t);if(n<=0||!buf){fail(t,EINVAL,__func__,"invalid scanline source/size");return -1;}
  uint32_t strip=UINT32_MAX;if(!vt_write_scanline(t->state,row,sample,(const uint8_t*)buf,(size_t)n,&strip)){bridge_fail(t,__func__);return -1;}
  t->row=row+1;t->strip=strip;t->directory_written=0;return 1;
}
tmsize_t TIFFWriteTile(TIFF *t,void *buf,uint32_t x,uint32_t y,uint32_t z,uint16_t sample){
  uint32_t tile=TIFFComputeTile(t,x,y,z,sample);if(tile==UINT32_MAX)return -1;
  tmsize_t n=TIFFTileSize(t);if(n<=0)return -1;return TIFFWriteEncodedTile(t,tile,buf,n);
}

int TIFFReadFromUserBuffer(TIFF *t,uint32_t k,void *input,tmsize_t n,void *output,tmsize_t wanted){
  if(!valid(t,__func__))return 0;
  if(n<0||wanted<0||(!input&&n)||(!output&&wanted)){fail(t,EINVAL,__func__,"invalid user buffer");return 0;}
  const uint8_t *p=vt_user_buffer(t->state,k,input,(size_t)n,(size_t)wanted);
  if(!p){bridge_fail(t,__func__);return 0;}
  if(wanted&&!vt_commit(output,(size_t)wanted,0,p,(size_t)wanted)){bridge_fail(t,__func__);return 0;}
  return 1;
}
