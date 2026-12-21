/* EFI PCI I/O owns translations for this controller. CPU and bus addresses can differ. */
typedef struct { void *cpu, *mapping; uint64_t bus; size_t size; } BcmDma;
static BcmDma bcm_arena;
static int bcm_claimed;
typedef EFI_STATUS (EFIAPI *BcmBarIo)(EFI_PCI_IO_PROTOCOL *,uint32_t,uint8_t,uint64_t,size_t,void *);

// ------------------------=
// FUNC: bcm_map
// DESC: Allocates a coherent PCI common buffer, checks the entire mapping and retains it for the session.
// ------------------=
static int bcm_map(size_t size) {
    if (bcm_claimed) return 0; /* hardware may still own descriptors until reboot */
    if (bcm_arena.cpu) return bcm_arena.size==size;
    if (!bt_pci->allocate_buffer || !bt_pci->free_buffer || !bt_pci->map || !bt_pci->unmap ||
        !size || size>8u*1024*1024) return 0;
    size_t pages=(size+4095)/4096, n=size;
    BcmDma region={0};
    if (bt_pci->allocate_buffer(bt_pci,0,4,pages,&region.cpu,0)!=EFI_SUCCESS) return 0;
    memset(region.cpu,0,size);
    EFI_STATUS status=bt_pci->map(bt_pci,2,region.cpu,&n,&region.bus,&region.mapping);
    if(status!=EFI_SUCCESS || n!=size || region.bus>=0xfffffe00ULL || size>0xfffffe00ULL-region.bus){
        if(status==EFI_SUCCESS && bt_pci->unmap(bt_pci,region.mapping)!=EFI_SUCCESS) return 0;
        bt_pci->free_buffer(bt_pci,pages,region.cpu);
        return 0;
    }
    region.size=size;
    bcm_arena=region;
    return 1;
}
// ------------------------=
// FUNC: bcm_read_board_file
// DESC: Reads a target-provisioned firmware component from the boot volume with an enforced upper bound.
// ------------------=
static int64_t bcm_read_board_file(unsigned kind,void *dest,size_t cap) {
    const CHAR16 *paths[]={L"\\EFI\\INFINITY\\BCM4388\\firmware.bin",L"\\EFI\\INFINITY\\BCM4388\\firmware.ptb",L"\\EFI\\INFINITY\\BCM4388\\beamforming.bin"};
    EFI_LOADED_IMAGE_PROTOCOL *image=NULL;
    EFI_SIMPLE_FILE_SYSTEM_PROTOCOL *fs=NULL;
    EFI_FILE_PROTOCOL *root=NULL,*file=NULL;
    EFI_GUID guid=loaded_image_guid;
    if(kind>=3 || bt_boot->handle_protocol(bt_image,&guid,(void **)&image)!=EFI_SUCCESS || !image) return -1;
    guid=simple_fs_guid;
    if(bt_boot->handle_protocol(image->device_handle,&guid,(void **)&fs)!=EFI_SUCCESS || !fs ||
        fs->open_volume(fs,&root)!=EFI_SUCCESS) return -1;
    int64_t result=-1;
    if(root->open(root,&file,(CHAR16 *)paths[kind],EFI_FILE_MODE_READ,0)==EFI_SUCCESS && file){
        uint64_t info[128]={0};
        size_t n=sizeof(info);
        guid=file_info_guid;
        if(file->get_info(file,&guid,&n,info)==EFI_SUCCESS && n>=80 && !(info[9]&16) && info[1] && info[1]<=cap){
            size_t bytes=(size_t)info[1];
            if(file->read(file,&bytes,dest)==EFI_SUCCESS && bytes==info[1]) result=(int64_t)bytes;
        }
        file->close(file);
    }
    root->close(root);
    return result;
}
// ------------------------=
// FUNC: bcm_platform
// DESC: Supplies privileged register access and bounded DMA memory for the BCM4388 controller owner.
// ------------------=
static int64_t bcm_platform(uint32_t op,uint8_t *data,size_t len){
    if(!bt_pci || !data) return -1;
    if(op==14 && len==1){
        typedef EFI_STATUS (EFIAPI *Open)(EFI_HANDLE,EFI_GUID *,void **,EFI_HANDLE,EFI_HANDLE,uint32_t);
        if(bcm_claimed) return -1;
        Open open=(Open)bt_boot->unused_31_35[1];
        void *interface=NULL;
        EFI_GUID guid=pci_io_guid;
        if(!open || open(bt_pci_handle,&guid,&interface,bt_image,bt_pci_handle,0x30)!=EFI_SUCCESS ||
            interface!=bt_pci || !bt_pci->attributes) return -1;
        // Enable memory decode and bus mastering only after exclusive ownership.
        if(bt_pci->attributes(bt_pci,2,0x600,NULL)!=EFI_SUCCESS) return -1;
        uint16_t command=0;
        if(bt_pci->pci.read(bt_pci,1,4,1,&command)!=EFI_SUCCESS) return -1;
        command |= 0x0400; /* poll completion rings, disable legacy INTx */
        if(bt_pci->pci.write(bt_pci,1,4,1,&command)!=EFI_SUCCESS) return -1;
        bcm_claimed=1;return 0;
    }
    if(op==10 && len==24){
        uint64_t size=read_u64(data);
        if(!bcm_map(size)) return -1;
        uint64_t info[3]={size,(uintptr_t)bcm_arena.cpu,bcm_arena.bus};
        memcpy(data,info,sizeof(info));return 0;
    }
    if(op==13 && len>1) return bcm_read_board_file(data[0],data+1,len-1);
    if((op==11 || op==12) && len==9){
        uint8_t bar=data[0];uint32_t offset=read_u32(data+1),value=read_u32(data+5);
        if(bar!=0 && bar!=2 && bar!=255) return -1;
        if(offset&3) return -1;
        EFI_STATUS status;
        if(bar==255) status=(op==11?bt_pci->pci.read:bt_pci->pci.write)(bt_pci,2,offset,1,&value);
        else {
            BcmBarIo fn=(BcmBarIo)(op==11?bt_pci->mem_read:bt_pci->mem_write);
            if(!fn) return -1;
            status=fn(bt_pci,2,bar,offset,1,&value);
        }
        if(status!=EFI_SUCCESS) return -1;
        memcpy(data+5,&value,sizeof(value));return 0;
    }
    return -1;
}
